-- What the local player wears: talks to the module that converts avatars, tells the server, and shows the avatars of
-- others as soon as their files are here.

-- What the module says: avatars, settings and options. Nil when the module is missing.
Sona.State = nil
-- The finished build of the worn avatar: { avatar, id, ticket, relay }.
Sona.Own = nil
-- The conversion that is running, or the last one: { avatar, relay, done, progress }.
Sona.Job = nil
-- The newest build of every avatar, by the avatar's id, so that menus can show it.
Sona.Latest = util.JSONToTable( file.Read( "sona/latest.json", "DATA" ) or "" ) or {}

if util.IsBinaryModuleInstalled( "sona" ) then require( "sona" ) end
Sona.HasModule = sona ~= nil and sona.state() ~= ""

local revision
local sentToggles

function Sona.Set( patch )
	if Sona.HasModule then sona.set( util.TableToJSON( patch ) ) end
end

-- The worn avatar's toggles as digits.
function Sona.Toggles()
	return Sona.ToggleDigits( Sona.Builds[ Sona.Own.id ], Sona.State.settings.toggles[ Sona.Own.avatar ] )
end

function Sona.Toggle( name, on )
	Sona.Set( { toggles = { [ Sona.Own.avatar ] = { [ name ] = on } } } )
end

-- Converts an avatar, unless that is done already, and calls done( build ) with its id and ticket.
function Sona.Convert( avatar, done )
	local relay = Sona.Relay()
	sona.build( avatar, relay )
	Sona.Job = { avatar = avatar, relay = relay, done = done, progress = { state = "working" } }
end

function Sona.IsBusy()
	return Sona.Job ~= nil and Sona.Job.progress.state == "working"
end

local function finished( job )
	local result = job.progress
	if not Sona.Mount( result.build ) then
		job.progress = { state = "failed", error = language.GetPhrase( "sona.mount_failed" ) }
		return
	end
	local content = file.Read( "sona/built/" .. result.build .. ".gma", "DATA" )
	local ticket = string.format( "%s:%d:%s:%s", result.build, result.size, result.hash or "", util.SHA256( content ) )
	local build = { avatar = job.avatar, id = result.build, ticket = ticket, relay = job.relay }
	Sona.Latest[ job.avatar ] = build
	file.Write( "sona/latest.json", util.TableToJSON( Sona.Latest ) )
	job.done( build )
end

local function putOn( build )
	-- The player may have chosen another avatar in the meantime.
	if build.avatar ~= Sona.State.settings.avatar then return end
	Sona.Own = build
	sentToggles = Sona.Toggles()
	net.Start( "sona_wear" )
	net.WriteString( build.ticket )
	net.WriteString( sentToggles )
	net.SendToServer()
end

local function takeOff()
	Sona.Own = nil
	net.Start( "sona_wear" )
	net.WriteString( "" )
	net.WriteString( "" )
	net.SendToServer()
end

-- Follows the settings and the avatar's files: converts again after every change.
local function follow()
	local worn = Sona.State.settings.avatar
	if worn == "" then
		if Sona.Own then takeOff() end
		return
	end
	local wanted, job = Sona.State.wanted, Sona.Job
	if not wanted or Sona.IsBusy() then return end
	local isOn = Sona.Own and Sona.Own.id == wanted and Sona.Own.relay == Sona.Relay()
	-- A conversion that failed or was cancelled would do so again, until something changes.
	local wasTried = job and job.wanted == wanted and job.relay == Sona.Relay()
	if isOn then
		local toggles = Sona.Toggles()
		if toggles == sentToggles then return end
		sentToggles = toggles
		net.Start( "sona_toggle" )
		net.WriteString( toggles )
		net.SendToServer()
	elseif not wasTried then
		Sona.Convert( worn, putOn )
		Sona.Job.wanted = wanted
	end
end

function Sona.Wear( avatar )
	if Sona.Job then Sona.Job.wanted = nil end
	if Sona.IsBusy() then sona.cancel() end
	Sona.Set( { avatar = avatar } )
end

hook.Add( "Think", "Sona.Module", function()
	if not Sona.HasModule or not IsValid( LocalPlayer() ) then return end
	local job = Sona.Job
	if job and job.progress.state == "working" then
		local answer = sona.progress()
		if answer ~= job.answer then
			job.answer, job.progress = answer, util.JSONToTable( answer )
			if job.progress.state == "done" then finished( job ) end
			hook.Run( "SonaChanged" )
		end
	end
	local now = sona.tick()
	if now ~= revision then
		revision = now
		Sona.State = util.JSONToTable( sona.state() )
		hook.Run( "SonaChanged" )
	end
end )

-- The host picks the relay for everyone. In a game of one's own that is the relay from Sona's settings.
timer.Create( "Sona.Follow", 0.5, 0, function()
	if not Sona.State or not IsValid( LocalPlayer() ) then return end
	if LocalPlayer():IsListenServerHost() and Sona.Relay() ~= string.TrimRight( Sona.State.settings.relay, "/" ) then
		RunConsoleCommand( "sona_relay", Sona.State.settings.relay )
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

-- Shows avatars on players. Those whose avatar is not here keep the model they had. A player whose avatar did not reach
-- the server still sees it, alone.
timer.Create( "Sona.Models", 0.25, 0, function()
	for _, ply in ipairs( player.GetAll() ) do
		local ticket = Sona.ReadTicket( ply:GetNW2String( "sona_build" ) )
		local isAlone = not ticket and ply == LocalPlayer() and Sona.Own ~= nil
		local id = ticket and ticket.id or isAlone and Sona.Own.id or nil
		local model
		if id and Sona.Builds[ id ] and Sona.IsShown( ply ) then
			if isAlone and not ply.SonaShown then ply.SonaBefore = ply:GetModel() end
			ply.SonaShown = id
			model = Sona.Model( id, "body" )
			Sona.Track( ply, id )
			if ply == LocalPlayer() then dressHands( id ) end
		elseif id or ply.SonaShown then
			model = id and ply:GetNW2String( "sona_stock" ) or ply.SonaBefore
			if ply.SonaShown then Sona.Untrack( ply ) end
			ply.SonaShown, ply.SonaBefore = nil, nil
		end
		if model and model ~= "" and ply:GetModel() ~= model then ply:SetModel( model ) end
	end
end )
