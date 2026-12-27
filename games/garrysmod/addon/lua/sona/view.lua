-- Third person, to see yourself in your avatar. Only in Sandbox and what is made from it, because elsewhere it would let players
-- look around corners.

local DISTANCE, ABOVE = 110, 8
local ROOM = Vector( 6, 6, 6 )

local isOn = CreateClientConVar( "sona_thirdperson", "0", true, false, "Shows you from behind." )

function Sona.InThirdPerson()
	local ply = LocalPlayer()
	if not isOn:GetBool() or not GAMEMODE.IsSandboxDerived then return false end
	if not ply:Alive() or ply:InVehicle() or GetViewEntity() ~= ply then return false end
	local weapon = ply:GetActiveWeapon()
	return not IsValid( weapon ) or weapon:GetClass() ~= "gmod_camera"
end

hook.Add( "CalcView", "Sona.View", function( ply, origin, angles, fov )
	if not Sona.InThirdPerson() then return end
	local place = origin - angles:Forward() * DISTANCE + angles:Up() * ABOVE
	local wall = util.TraceHull( { start = origin, endpos = place, mins = -ROOM, maxs = ROOM, filter = ply, mask = MASK_SOLID_BRUSHONLY } )
	return { origin = wall.HitPos, angles = angles, fov = fov, drawviewer = true }
end )
