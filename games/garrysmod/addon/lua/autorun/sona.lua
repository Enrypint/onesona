-- Loads Sona on the server and in the game of every player.

Sona = {}

local shared = { "builds", "looks" }
local client = { "wearing", "notice", "faces", "window", "spawnmenu", "wheel", "view", "doll" }

for _, name in ipairs( shared ) do
	AddCSLuaFile( "sona/" .. name .. ".lua" )
	include( "sona/" .. name .. ".lua" )
end

for _, name in ipairs( client ) do
	AddCSLuaFile( "sona/" .. name .. ".lua" )
	if CLIENT then include( "sona/" .. name .. ".lua" ) end
end

if SERVER then
	include( "sona/server.lua" )
	resource.AddSingleFile( "materials/icon64/sona.png" )
	resource.AddSingleFile( "resource/localization/en/sona.properties" )
	resource.AddSingleFile( "resource/localization/ru/sona.properties" )
end
