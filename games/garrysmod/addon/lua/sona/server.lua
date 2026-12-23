-- The server decides who wears what. It dresses players, NPCs and ragdolls, and everyone else sees the result.

util.AddNetworkString( "sona_wear" )
util.AddNetworkString( "sona_toggle" )
util.AddNetworkString( "sona_spawn" )
util.AddNetworkString( "sona_sound" )

-- A hit that takes at least this share of full health is a big one, as everywhere in Sona.
local BIG_HIT = 0.25
local LOW_HEALTH = 0.2
-- Ragdolls have no health. This is what a player has.
local RAGDOLL_HEALTH = 100

-- What every wearer has on: { id, toggles, untils }. `untils` holds when each reaction ends.
local worn = {}
-- The last ticket and toggles seen for every build, for NPCs and ragdolls.
local tickets = {}

local function refresh( ent )
	local state = worn[ ent ]
	local digits = { state.toggles }
	for _, ends in ipairs( state.untils ) do table.insert( digits, ends > CurTime() and "1" or "0" ) end
	local active = table.concat( digits )
	if active == state.active then return end
	state.active = active
	ent:SetNW2String( "sona_active", active )
	Sona.Dress( ent, state.id, active )
end

local function dress( ent, id, ticket, toggles )
	local build = Sona.Builds[ id ]
	if #toggles ~= #build.toggles or string.find( toggles, "[^01]" ) then toggles = Sona.ToggleDigits( build ) end
	local state = { id = id, build = build, toggles = toggles, untils = {} }
	for i in ipairs( build.reactions ) do state.untils[ i ] = 0 end
	worn[ ent ] = state
	tickets[ id ] = { ticket = ticket, toggles = toggles }
	ent:SetNW2String( "sona_build", ticket )
	refresh( ent )
end

-- Starts reactions. For the states of health `on` says whether they begin or end; hits and deaths are over at once.
local function trigger( ent, name, on, strength )
	local state = worn[ ent ]
	if not state then return end
	local isState = on ~= nil
	for i, reaction in ipairs( state.build.reactions ) do
		local fits = not reaction.tier or ( reaction.tier == "big" ) == ( strength >= BIG_HIT )
		if reaction.on == name and fits then
			local begins = on ~= false and not ( isState and state.untils[ i ] > CurTime() )
			state.untils[ i ] = isState and ( on and math.huge or 0 ) or CurTime() + reaction.seconds
			local sound = begins and reaction.sounds[ math.random( math.max( #reaction.sounds, 1 ) ) ]
			if sound then
				net.Start( "sona_sound" )
				net.WriteEntity( ent )
				net.WriteString( state.id .. "/" .. sound )
				net.SendPAS( ent:GetPos() )
			end
		end
	end
	refresh( ent )
end

local function wear( ply, id, ticket, toggles )
	if not worn[ ply ] then ply:SetNW2String( "sona_stock", ply:GetModel() ) end
	ply:SetModel( Sona.Model( id, "body" ) )
	dress( ply, id, ticket, toggles )
	ply:SetupHands()
end

local function takeOff( ply )
	if not worn[ ply ] then return end
	worn[ ply ] = nil
	ply:SetNW2String( "sona_build", "" )
	ply:SetNW2String( "sona_active", "" )
	hook.Run( "PlayerSetModel", ply )
	ply:SetupHands()
end

-- Downloads and new models cost time, so nobody may ask for them all the time.
local function mayAsk( ply )
	if ( ply.SonaNext or 0 ) > CurTime() then return false end
	ply.SonaNext = CurTime() + 0.5
	return true
end

net.Receive( "sona_wear", function( _, ply )
	local ticket, toggles = net.ReadString(), net.ReadString()
	if ticket == "" then return takeOff( ply ) end
	if not mayAsk( ply ) then return end
	ply.SonaWants = ticket
	Sona.Fetch( ticket, function( id )
		if id and IsValid( ply ) and ply.SonaWants == ticket then wear( ply, id, ticket, toggles ) end
	end )
end )

net.Receive( "sona_toggle", function( _, ply )
	local toggles, state = net.ReadString(), worn[ ply ]
	if not state or #toggles ~= #state.toggles or string.find( toggles, "[^01]" ) then return end
	state.toggles = toggles
	refresh( ply )
end )

net.Receive( "sona_spawn", function( _, ply )
	local kind, ticket, toggles = net.ReadString(), net.ReadString(), net.ReadString()
	if not Spawn_NPC or not mayAsk( ply ) then return end
	Sona.Fetch( ticket, function( id )
		if not id or not IsValid( ply ) then return end
		tickets[ id ] = { ticket = ticket, toggles = toggles }
		if kind == "ragdoll" then
			GMODSpawnRagdoll( ply, Sona.Model( id, "body" ), 0, "" )
		elseif kind == "friend" then
			Spawn_NPC( ply, "sona_" .. id .. "_friend", "weapon_smg1" )
		elseif kind == "foe" then
			Spawn_NPC( ply, "sona_" .. id .. "_foe", "weapon_ar2" )
		end
	end )
end )

-- Also catches copies made with the duplicator and entities from saves.
local function dressSpawned( ent )
	local id = string.match( ent:GetModel() or "", "^models/sona/(%x+)/" )
	if not id or not Sona.Builds[ id ] then return end
	local known = tickets[ id ] or { ticket = id .. ":0::" .. string.rep( "0", 64 ), toggles = "" }
	dress( ent, id, known.ticket, known.toggles )
end

hook.Add( "PlayerSpawnedNPC", "Sona", function( _, npc ) dressSpawned( npc ) end )
hook.Add( "PlayerSpawnedRagdoll", "Sona", function( _, _, ragdoll ) dressSpawned( ragdoll ) end )
hook.Add( "EntityRemoved", "Sona", function( ent ) worn[ ent ] = nil end )

hook.Add( "PlayerSetModel", "Sona", function( ply )
	local state = worn[ ply ]
	if not state then return end
	ply:SetModel( Sona.Model( state.id, "body" ) )
	return true
end )

hook.Add( "PlayerSetHandsModel", "Sona", function( ply, hands )
	local state = worn[ ply ]
	if not state or not state.build.hands then return end
	hands:SetModel( Sona.Model( state.id, "arms" ) )
	hands:SetSkin( 0 )
	return true
end )

hook.Add( "PlayerSpawn", "Sona", function( ply )
	local state = worn[ ply ]
	if not state then return end
	for i in ipairs( state.untils ) do state.untils[ i ] = 0 end
	-- The gamemode sets the model after this hook, and with it all bodygroups.
	timer.Simple( 0, function()
		if not IsValid( ply ) or worn[ ply ] ~= state then return end
		state.active = nil
		refresh( ply )
	end )
end )

hook.Add( "PostEntityTakeDamage", "Sona", function( ent, damage, wasTaken )
	if not wasTaken then return end
	local health = ent:GetMaxHealth() > 0 and ent:GetMaxHealth() or RAGDOLL_HEALTH
	trigger( ent, "damaged", nil, damage:GetDamage() / health )
	local attacker = damage:GetAttacker()
	if attacker ~= ent then trigger( attacker, "attacking", nil, 1 ) end
end )

local function died( victim, attacker )
	trigger( victim, "dying", nil, 1 )
	trigger( victim, "dead", true, 1 )
	if attacker ~= victim then trigger( attacker, "killing", nil, 1 ) end
end

hook.Add( "PlayerDeath", "Sona", function( victim, _, attacker ) died( victim, attacker ) end )
hook.Add( "OnNPCKilled", "Sona", function( npc, attacker ) died( npc, attacker ) end )

hook.Add( "CreateEntityRagdoll", "Sona", function( owner, ragdoll )
	local state = worn[ owner ]
	if not state then return end
	dress( ragdoll, state.id, tickets[ state.id ].ticket, state.toggles )
	trigger( ragdoll, "dead", true, 1 )
end )

timer.Create( "Sona", 0.1, 0, function()
	for ent, state in pairs( worn ) do
		if ent:IsPlayer() or ent:IsNPC() then
			local isAlive = ent:Health() > 0
			trigger( ent, "lowHealth", isAlive and ent:Health() <= ent:GetMaxHealth() * LOW_HEALTH, 1 )
			trigger( ent, "burning", isAlive and ent:IsOnFire(), 1 )
		else
			refresh( ent )
		end
	end
end )
