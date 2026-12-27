-- Checks converted avatars inside a Garry's Mod dedicated server, then closes it. See "Test" in the README.

local STOCK = "models/player/group01/male_07.mdl"
local BODIES = 18

local function report( ok, text )
	print( ( ok and "[sona] ok      " or "[sona] FAILED  " ) .. text )
end

local function spawn( class, model, place )
	local ent = ents.Create( class )
	ent:SetModel( model )
	ent:SetPos( place )
	ent:Spawn()
	ent:Activate()
	return ent
end

local function bone( ent, name )
	return ent:GetBoneMatrix( ent:LookupBone( "ValveBiped.Bip01_" .. name ) )
end

-- An animation has to turn every bone as it does on the game's own character, with the feet on the ground.
local function checkAnimation( build, model, sequence, place )
	local avatar, stock = spawn( "prop_dynamic", model, place ), spawn( "prop_dynamic", STOCK, place )
	for _, ent in ipairs( { avatar, stock } ) do
		ent:ResetSequence( ent:LookupSequence( sequence ) )
		ent:SetCycle( 0.3 )
		ent:SetPlaybackRate( 0 )
	end
	timer.Simple( 1, function()
		local worst, where = 0, ""
		for _, name in ipairs( { "Pelvis", "Spine4", "Head1", "L_UpperArm", "R_Forearm", "R_Hand", "L_Thigh", "R_Calf", "L_Foot" } ) do
			local turn = bone( avatar, name ):GetAngles():Forward():Dot( bone( stock, name ):GetAngles():Forward() )
			local angle = math.deg( math.acos( math.Clamp( turn, -1, 1 ) ) )
			if angle > worst then worst, where = angle, name end
		end
		report( worst < 5, string.format( "%s turns bones as the game does, worst %.1f degrees at %s", sequence, worst, where ) )
		local foot = math.min( bone( avatar, "L_Foot" ):GetTranslation().z, bone( avatar, "R_Foot" ):GetTranslation().z ) - place.z
		-- Players see the avatar raised by this, but the server does not raise it.
		foot = foot + Sona.Lift( build, bone( avatar, "Pelvis" ):GetTranslation().z - place.z )
		report( foot > 0 and foot < 10, string.format( "%s keeps the lower foot %.1f above the ground", sequence, foot ) )
	end )
end

local function checkBuild( id, place )
	for _, kind in ipairs( { "body", "arms", "friend", "foe" } ) do
		report( util.IsValidModel( Sona.Model( id, kind ) ), id .. " " .. kind .. " loads" )
	end
	local body = Sona.Model( id, "body" )
	report( util.IsValidRagdoll( body ), id .. " is a ragdoll" )
	for i, sequence in ipairs( { "idle_all_01", "walk_all", "cwalk_all" } ) do
		checkAnimation( Sona.Builds[ id ], body, sequence, place + Vector( i * 100, 0, 0 ) )
	end
	local ragdoll = spawn( "prop_ragdoll", body, place + Vector( 0, 200, 40 ) )
	report( ragdoll:GetPhysicsObjectCount() == BODIES, id .. " has " .. ragdoll:GetPhysicsObjectCount() .. " bodies" )
	local friend = spawn( "npc_citizen", Sona.Model( id, "friend" ), place + Vector( 0, 400, 10 ) )
	local foe = spawn( "npc_combine_s", Sona.Model( id, "foe" ), place + Vector( 0, 600, 10 ) )
	timer.Simple( 8, function()
		local far, speed = 0, 0
		for i = 0, ragdoll:GetPhysicsObjectCount() - 1 do
			local part = ragdoll:GetPhysicsObjectNum( i )
			far = math.max( far, part:GetPos():Distance( ragdoll:GetPos() ) )
			speed = math.max( speed, part:GetVelocity():Length() )
		end
		report( far < 80 and speed < 5, string.format( "the ragdoll lies still in one piece, reach %.0f, speed %.1f", far, speed ) )
		for _, npc in ipairs( { friend, foe } ) do
			report( IsValid( npc ) and npc:SelectWeightedSequence( ACT_IDLE ) >= 0, npc:GetClass() .. " knows how to stand" )
		end
	end )
end

hook.Add( "InitPostEntity", "Sona.Check", function()
	for _, name in ipairs( file.Find( "sona/built/*.gma", "DATA" ) ) do Sona.Mount( string.StripExtension( name ) ) end
	timer.Simple( 2, function()
		local ground = util.TraceLine( { start = Vector( 0, 0, 0 ), endpos = Vector( 0, 0, -20000 ) } ).HitPos
		local count = 0
		for id in pairs( Sona.Builds ) do
			checkBuild( id, ground + Vector( count * 600, 0, 0 ) )
			count = count + 1
		end
		report( count > 0, count .. " builds found" )
		timer.Simple( 12, function() engine.CloseServer() end )
	end )
end )
