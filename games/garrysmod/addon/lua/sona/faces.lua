-- Puts materials on avatars, moves their faces, keeps their feet on the ground and plays the sounds of reactions, for those
-- who see them.

-- Time constant of a change of expression, in seconds.
local EASE = 0.06
local BLINK = 0.16

-- Every entity here that shows an avatar: { id, given, active, shapes, weights, blinkAt, lift }.
local tracked = {}
-- Sounds stop when Lua forgets them.
local playing = {}

-- `active` gives the looks of an entity that exists only in this game, so that no server knows them.
function Sona.Track( ent, id, active )
	if not IsValid( ent ) then return end
	if not tracked[ ent ] or tracked[ ent ].id ~= id then
		tracked[ ent ] = { id = id, weights = {}, blinkAt = CurTime() + math.Rand( 1, 5 ), lift = 0 }
	end
	tracked[ ent ].given = active
end

function Sona.Untrack( ent )
	tracked[ ent ] = nil
	for i = 0, 31 do ent:SetSubMaterial( i ) end
	ent:ManipulateBonePosition( 0, vector_origin )
end

-- The active looks of an entity. The server knows them, unless it does not have the avatar, or still the one before.
function Sona.ActiveLooks( ent, id )
	local isKnown = string.sub( ent:GetNW2String( "sona_build" ), 1, #id ) == id
	local active = tracked[ ent ] and tracked[ ent ].given or isKnown and ent:GetNW2String( "sona_active" ) or ""
	if active ~= "" then return active end
	return Sona.Own and Sona.Own.id == id and Sona.Toggles() or Sona.ToggleDigits( Sona.Builds[ id ] )
end

local function animate( ent, state, dt )
	local active = Sona.ActiveLooks( ent, state.id )
	if active ~= state.active then
		state.active = active
		local _, _, shapes = Sona.Combine( Sona.Builds[ state.id ], active )
		state.shapes, state.holdsEyes = shapes, false
		for _, lid in ipairs( Sona.Builds[ state.id ].lids or {} ) do
			if ( shapes[ lid ] or 0 ) ~= 0 then state.holdsEyes = true end
		end
		Sona.Dress( ent, state.id, active )
	end
	local blink = 0
	if not state.isDead and not state.holdsEyes then
		if CurTime() > state.blinkAt + BLINK then state.blinkAt = CurTime() + math.Rand( 1.5, 5.5 ) end
		if CurTime() > state.blinkAt then blink = 1 end
	end
	local ease = 1 - math.exp( -dt / EASE )
	local function move( name, target )
		local weight = state.weights[ name ] or 0
		if weight == 0 and target == 0 then return end
		weight = math.abs( target - weight ) < 0.002 and target or weight + ( target - weight ) * ease
		state.weights[ name ] = weight
		local flex = ent:GetFlexIDByName( name )
		if flex then ent:SetFlexWeight( flex, weight ) end
	end
	for name in pairs( Sona.Builds[ state.id ].shapes ) do
		if name ~= "blink" and name ~= "aa" then move( name, state.shapes[ name ] or 0 ) end
	end
	move( "blink", state.shapes.blink or blink )
	-- As loud as the game takes a voice for its own faces.
	local voice = ent:IsPlayer() and ent:IsSpeaking() and math.min( ent:VoiceVolume() * 2, 1 ) or 0
	move( "aa", math.max( state.shapes.aa or 0, voice ) )
end

local function stand( ent, state )
	local pelvis = ent:GetBoneMatrix( 0 )
	if not pelvis then return end
	-- The bones are from the last frame and contain the last lift.
	local height = pelvis:GetTranslation().z - ent:GetPos().z - state.lift
	state.lift = Sona.Lift( Sona.Builds[ state.id ], height )
	ent:ManipulateBonePosition( 0, Vector( 0, 0, state.lift ) )
end

hook.Add( "Think", "Sona.Faces", function()
	for ent, state in pairs( tracked ) do
		if not IsValid( ent ) then
			tracked[ ent ] = nil
		elseif not ent:IsDormant() and string.find( ent:GetModel() or "", state.id, 1, true ) then
			animate( ent, state, RealFrameTime() )
			if not ent:IsRagdoll() then stand( ent, state ) end
		end
	end
	for i = #playing, 1, -1 do
		if playing[ i ]:GetState() == GMOD_CHANNEL_STOPPED then table.remove( playing, i ) end
	end
end )

-- Corpses exist only on this computer. They keep the clothes and get the look of death.
hook.Add( "CreateClientsideRagdoll", "Sona", function( ent, ragdoll )
	local state = tracked[ ent ]
	if not state then return end
	Sona.Track( ragdoll, state.id, Sona.DeadDigits( Sona.Builds[ state.id ], Sona.ActiveLooks( ent, state.id ) ) )
	tracked[ ragdoll ].isDead = true
end )

net.Receive( "sona_sound", function()
	local ent, name = net.ReadEntity(), net.ReadString()
	if not tracked[ ent ] or not string.match( name, "^%x+/[%w_%.]+$" ) then return end
	local volume = Sona.State and Sona.State.settings.volume or 0.8
	-- The game's own sounds allow few sample rates. This player takes any file.
	sound.PlayFile( "sound/sona/" .. name, "3d mono noplay", function( channel )
		if not IsValid( channel ) or not IsValid( ent ) then return end
		channel:SetPos( ent:WorldSpaceCenter() )
		channel:Set3DFadeDistance( 200, 4000 )
		channel:SetVolume( volume )
		channel:Play()
		table.insert( playing, channel )
	end )
end )
