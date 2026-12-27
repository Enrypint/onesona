-- What the local player wears: talks to the module that converts avatars, tells the server, and shows the avatars of
-- others as soon as their files are here.
--
-- Nothing here waits for anything. Twice a second, and after every change of the settings, `follow` looks at what is there
-- and takes the next steps: it puts on the newest build of the chosen avatar, offers it to others, and converts what has
-- changed, the chosen avatar first and then all others, so that a click finds them ready.

-- How long to wait before asking a relay again that refused an avatar or did not answer, in seconds.
local RETRY = 300

-- What the module says: avatars, settings and options. Nil when the module is missing.
Sona.State = nil
-- What is on: { avatar, id, ticket, toggles }, the last two as the server heard them. While a new version of the avatar is
-- converted, this is the one before.
Sona.Own = nil
-- The conversion that is running, or the last one: { avatar, id, progress }.
Sona.Job = nil
-- Why an avatar's last conversion ended without a build, by the avatar's id.
Sona.Failures = {}

if util.IsBinaryModuleInstalled( "sona" ) then require( "sona" ) end
Sona.HasModule = sona ~= nil and sona.state() ~= ""

local revision
-- Builds that need no second try, by id.
local tried = {}
-- Uploads of this session by the build's id: { relay, time, state, ticket, error }. One runs at a time.
local uploads, uploading = {}, nil
-- Ragdolls and NPCs that the player has asked for: { avatar, kind }.
local wishes = {}

function Sona.Set( patch )
	if Sona.HasModule then sona.set( util.TableToJSON( patch ) ) end
end

-- An avatar as the module describes it.
function Sona.Find( id )
	for _, avatar in ipairs( Sona.State.avatars ) do
		if avatar.id == id then return avatar end
	end
end

-- The worn avatar's toggles as digits.
function Sona.Toggles()
	return Sona.ToggleDigits( Sona.Builds[ Sona.Own.id ], Sona.State.settings.toggles[ Sona.Own.avatar ] )
end

-- Of the toggles in one group only one stays on.
function Sona.Toggle( name, on )
	local toggles, group, switched = Sona.Builds[ Sona.Own.id ].toggles, nil, { [ name ] = on }
	for _, toggle in ipairs( toggles ) do
		if toggle.name == name then group = toggle.group end
	end
	for _, toggle in ipairs( toggles ) do
		if on and group and toggle.group == group and toggle.name ~= name then switched[ toggle.name ] = false end
	end
	Sona.Set( { toggles = { [ Sona.Own.avatar ] = switched } } )
end

-- Plays a reaction for everybody around, or starts and ends it if it is a state.
function Sona.Play( number )
	net.Start( "sona_play" )
	net.WriteUInt( number, 9 )
	net.SendToServer()
end

function Sona.IsBusy()
	return Sona.Job ~= nil and Sona.Job.progress.state == "working"
end

-- Whether an avatar can be worn at once: ready, working, waiting or failed.
function Sona.Status( avatar )
	if avatar.error or Sona.Failures[ avatar.id ] then return "failed" end
	if Sona.IsBusy() and Sona.Job.avatar == avatar.id then return "working" end
	local latest = Sona.Latest[ avatar.id ]
	return latest and latest.id == avatar.build and "ready" or "waiting"
end

-- What the running conversion does, and how far it is from 0 to 1. Nil before the first step.
function Sona.Progress()
	local progress, avatar = Sona.Job.progress, Sona.Find( Sona.Job.avatar )
	if not progress.step then return end
	local step = language.GetPhrase( "sona.step." .. progress.step )
	local text = string.format( language.GetPhrase( "sona.step" ), avatar and avatar.name or "", progress.number, progress.steps, step )
	return text, ( progress.number - 0.5 ) / progress.steps
end

local function remember( avatar, id )
	Sona.Latest[ avatar ] = id and { id = id }
	file.Write( "sona/latest.json", util.TableToJSON( Sona.Latest ) )
	hook.Run( "SonaChanged" )
end

-- Whether the build that an avatar should have is here. It may be there from before, when an option is back to what it was.
local function isReady( avatar )
	if not Sona.Mount( avatar.build ) then return false end
	local latest = Sona.Latest[ avatar.id ]
	if not latest or latest.id ~= avatar.build then remember( avatar.id, avatar.build ) end
	return true
end

-- Whether the player waits for an avatar. All others are converted in the background.
function Sona.IsAwaited( id )
	if id == Sona.State.settings.avatar then return true end
	for _, wish in ipairs( wishes ) do
		if wish.avatar == id then return true end
	end
	return false
end

-- The avatar to convert next, and whether the player waits for it.
local function nextAvatar()
	local later
	for _, avatar in ipairs( Sona.State.avatars ) do
		local isUrgent = Sona.IsAwaited( avatar.id )
		-- Servers can read all builds, so there is none of a private avatar before it is worn.
		if avatar.build and not tried[ avatar.build ] and ( isUrgent or not avatar.isPrivate ) and not isReady( avatar ) then
			if isUrgent then return avatar, true end
			later = later or avatar
		end
	end
	return later, false
end

local function prepare()
	local avatar, isUrgent = nextAvatar()
	if not Sona.IsBusy() then
		if not avatar then return end
		tried[ avatar.build ], Sona.Failures[ avatar.id ] = true, nil
		sona.build( avatar.id )
		Sona.Job = { avatar = avatar.id, id = avatar.build, progress = { state = "working" } }
		return
	end
	-- What the player waits for goes first, and nobody needs a build of what has changed meanwhile.
	local job = Sona.Job
	local current = Sona.Find( job.avatar )
	local isOld = not current or current.build ~= job.id
	if isOld or isUrgent and not Sona.IsAwaited( job.avatar ) then
		tried[ job.id ] = nil
		sona.cancel()
	end
end

local function finished( job )
	local progress = job.progress
	if progress.state == "done" and Sona.Mount( job.id ) then
		remember( job.avatar, job.id )
	elseif progress.state == "done" then
		Sona.Failures[ job.avatar ] = language.GetPhrase( "sona.mount_failed" )
	elseif tried[ job.id ] then
		Sona.Failures[ job.avatar ] = progress.error or language.GetPhrase( "sona.cancelled" )
	end
end

local function hasCompany()
	for _, ply in ipairs( player.GetAll() ) do
		if ply ~= LocalPlayer() and not ply:IsBot() then return true end
	end
	return false
end

-- The ticket of an avatar's build, or nil while the relay does not have it yet. It is blank when nobody else is here or may
-- have the avatar.
local function getTicket( avatar, id )
	local relay, known = Sona.Relay(), Sona.Find( avatar )
	if relay == "" or not known or known.isPrivate or not hasCompany() then return Sona.BlankTicket( id ) end
	-- A new game starts with the usual relay. The one from the host's settings takes a moment to arrive.
	if LocalPlayer():IsListenServerHost() and relay ~= Sona.State.relay then return Sona.BlankTicket( id ) end
	local upload = uploads[ id ]
	if upload and upload.relay == relay then
		if upload.state == "done" then return upload.ticket end
		if upload.state == "failed" and RealTime() < upload.time + RETRY then return Sona.BlankTicket( id ) end
	end
	if uploading then return end
	uploading = { relay = relay, state = "working" }
	uploads[ id ] = uploading
	sona.share( id, relay )
end

local function followUpload()
	if not uploading then return end
	local answer = util.JSONToTable( sona.shared() )
	if answer.state == "working" then return end
	table.Merge( uploading, answer )
	uploading.time = RealTime()
	uploading = nil
	hook.Run( "SonaChanged" )
end

-- How far the way of the worn avatar to other players is: nil without a relay, else working, done or failed, and why.
function Sona.Sharing()
	local upload = uploads[ Sona.Own.id ]
	if upload and upload.relay == Sona.Relay() then return upload.state, upload.error end
end

local function takeOff()
	Sona.Own = nil
	net.Start( "sona_wear" )
	net.WriteString( "" )
	net.WriteString( "" )
	net.SendToServer()
	hook.Run( "SonaChanged" )
end

local function wear()
	local worn = Sona.State.settings.avatar
	if worn == "" then
		if Sona.Own then takeOff() end
		return
	end
	local latest = Sona.Latest[ worn ]
	if latest and ( not Sona.Own or Sona.Own.avatar ~= worn or Sona.Own.id ~= latest.id ) and Sona.Mount( latest.id ) then
		Sona.Own = { avatar = worn, id = latest.id }
		hook.Run( "SonaChanged" )
	end
	local own = Sona.Own
	if not own then return end
	-- The player need not wait for the upload. A server on another computer does.
	local ticket, toggles = getTicket( own.avatar, own.id ) or own.ticket or Sona.BlankTicket( own.id ), Sona.Toggles()
	if ticket ~= own.ticket then
		net.Start( "sona_wear" )
		net.WriteString( ticket )
		net.WriteString( toggles )
		net.SendToServer()
	elseif toggles ~= own.toggles then
		net.Start( "sona_toggle" )
		net.WriteString( toggles )
		net.SendToServer()
	end
	own.ticket, own.toggles = ticket, toggles
end

local function grantWishes()
	for i = #wishes, 1, -1 do
		local wish = wishes[ i ]
		local latest = Sona.Latest[ wish.avatar ]
		local ticket = latest and Sona.Mount( latest.id ) and getTicket( wish.avatar, latest.id )
		if ticket then
			net.Start( "sona_spawn" )
			net.WriteString( wish.kind )
			net.WriteString( ticket )
			net.WriteString( Sona.ToggleDigits( Sona.Builds[ latest.id ], Sona.State.settings.toggles[ wish.avatar ] ) )
			net.SendToServer()
		end
		if ticket or not latest and Sona.Failures[ wish.avatar ] then table.remove( wishes, i ) end
	end
end

local function follow()
	prepare()
	followUpload()
	wear()
	grantWishes()
end

-- The player asks for an avatar, so one that failed or was cancelled gets another chance.
local function retry( id )
	local avatar = Sona.Find( id )
	if avatar and avatar.build and not ( Sona.IsBusy() and Sona.Job.id == avatar.build ) then tried[ avatar.build ] = nil end
	Sona.Failures[ id ] = nil
end

function Sona.Wear( id )
	retry( id )
	Sona.Set( { avatar = id } )
end

-- Asks for a "ragdoll", a "friend" or a "foe".
function Sona.Spawn( id, kind )
	retry( id )
	table.insert( wishes, { avatar = id, kind = kind } )
	grantWishes()
end

-- Avatars that are gone, and private ones that are off, so that their builds can go too. The list is empty until the module
-- has read the folder.
local function forget()
	if #Sona.State.avatars == 0 then return end
	for id in pairs( Sona.Latest ) do
		local avatar = Sona.Find( id )
		if not avatar or avatar.isPrivate and not Sona.IsAwaited( id ) then remember( id, nil ) end
	end
end

hook.Add( "Think", "Sona.Module", function()
	if not Sona.HasModule or not IsValid( LocalPlayer() ) then return end
	local job = Sona.Job
	if Sona.IsBusy() then
		local answer = sona.progress()
		if answer ~= job.answer then
			job.answer, job.progress = answer, util.JSONToTable( answer )
			if not Sona.IsBusy() then finished( job ) end
			hook.Run( "SonaChanged" )
		end
	end
	local now = sona.tick()
	if now ~= revision then
		revision = now
		Sona.State = util.JSONToTable( sona.state() )
		forget()
		follow()
		hook.Run( "SonaChanged" )
	end
end )

timer.Create( "Sona.Follow", 0.5, 0, function()
	if not Sona.State or not IsValid( LocalPlayer() ) then return end
	-- The host picks the relay for everyone. In a game of one's own that is the relay from Sona's settings.
	if LocalPlayer():IsListenServerHost() and GetConVar( "sona_relay" ):GetString() ~= Sona.State.relay then
		RunConsoleCommand( "sona_relay", Sona.State.relay )
	end
	follow()
end )

-- Whether the avatar of an entity may be seen. Players can turn off those of others.
function Sona.IsShown( ent )
	return ent == LocalPlayer() or not Sona.State or Sona.State.settings.showOthers
end

hook.Add( "EntityNetworkedVarChanged", "Sona", function( ent, name, _, ticket )
	if name ~= "sona_build" or ticket == "" or not Sona.IsShown( ent ) then return end
	Sona.Fetch( ticket, function( id )
		if id and not ent:IsPlayer() then Sona.Track( ent, id ) end
	end )
end )

local function dressHands( id )
	local hands = LocalPlayer():GetHands()
	if not IsValid( hands ) or not Sona.Builds[ id ].hands then return end
	local active = Sona.ActiveLooks( LocalPlayer(), id )
	if hands:GetModel() ~= Sona.Model( id, "arms" ) then
		hands:SetModel( Sona.Model( id, "arms" ) )
	elseif hands.SonaActive == active then
		return
	end
	hands.SonaActive = active
	Sona.Dress( hands, id, active )
end

-- Shows avatars on players. Those whose avatar is not here keep the model they had. The player's own is the one from this
-- computer: the server may get it later or never.
timer.Create( "Sona.Models", 0.25, 0, function()
	for _, ply in ipairs( player.GetAll() ) do
		local ticket = Sona.ReadTicket( ply:GetNW2String( "sona_build" ) )
		local own = ply == LocalPlayer() and Sona.Own
		local id = own and own.id or ticket and ticket.id
		local model
		if id and Sona.Builds[ id ] and Sona.IsShown( ply ) then
			if not ticket and not ply.SonaShown then ply.SonaBefore = ply:GetModel() end
			ply.SonaShown = id
			model = Sona.Model( id, "body" )
			Sona.Track( ply, id )
			if ply == LocalPlayer() then dressHands( id ) end
		elseif id or ply.SonaShown then
			model = ticket and ply:GetNW2String( "sona_stock" ) or ply.SonaBefore
			if ply.SonaShown then Sona.Untrack( ply ) end
			ply.SonaShown, ply.SonaBefore = nil, nil
		end
		if model and model ~= "" and ply:GetModel() ~= model then ply:SetModel( model ) end
	end
end )
