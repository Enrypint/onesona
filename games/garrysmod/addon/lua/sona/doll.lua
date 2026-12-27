-- The doll: your avatar in a corner of the screen, doing what you do. It is no copy but the player itself, drawn once more
-- with a camera in front of it.

-- Health and ammunition stand below this part of the screen's height.
local BOTTOM = 0.9
-- Degrees between the camera and the avatar's front. The avatar looks towards the middle of the screen.
local TURN = 20

local drawHud = GetConVar( "cl_drawhud" )
local isDrawing = false

-- In first person the game does not draw the player, except while this says so.
hook.Add( "ShouldDrawLocalPlayer", "Sona.Doll", function()
	if isDrawing then return true end
end )

-- The corner, or false when the doll is off, and the size in percent of the screen's height.
function Sona.DollOptions()
	local saved = Sona.State.settings.games.garrysmod or {}
	return saved.doll ~= false and ( saved.dollCorner or "topLeft" ), saved.dollSize or 25
end

local function drawPlayer( ply, turn, x, y, size )
	local _, top = ply:GetModelBounds()
	local origin, angle = Sona.Camera( top.z )
	origin:Rotate( Angle( 0, ply:EyeAngles().y + turn, 0 ) )
	angle.y = angle.y + ply:EyeAngles().y + turn
	isDrawing = true
	cam.Start3D( ply:GetPos() + origin, angle, Sona.CAMERA_FOV, x, y, size, size, 5, 4096 )
	render.ClearDepth( false )
	render.SuppressEngineLighting( true )
	render.ResetModelLighting( 0.8, 0.8, 0.8 )
	render.SetModelLighting( BOX_TOP, 1, 1, 1 )
	-- Nothing else needs the player's bones in first person, so they may be old.
	ply:SetupBones()
	ply:DrawModel()
	local weapon = ply:GetActiveWeapon()
	if IsValid( weapon ) then weapon:DrawModel() end
	render.SuppressEngineLighting( false )
	cam.End3D()
	isDrawing = false
	-- The game remembers what the hook said until the next camera. Muzzle flashes depend on it.
	cam.Start2D()
	cam.End2D()
end

hook.Add( "HUDPaint", "Sona.Doll", function()
	local ply = LocalPlayer()
	if not Sona.State or not ply.SonaShown or not drawHud:GetBool() then return end
	local corner, percent = Sona.DollOptions()
	if not corner or not ply:Alive() or ply:InVehicle() then return end
	if Sona.InThirdPerson() or ply:ShouldDrawLocalPlayer() or GetViewEntity() ~= ply or IsValid( g_SpawnMenu ) and g_SpawnMenu:IsVisible() then return end

	local size, isRight = math.Round( ScrH() * percent / 100 ), corner == "topRight" or corner == "bottomRight"
	local y = 0
	local weapon = ply:GetActiveWeapon()
	if corner == "bottomLeft" or corner == "bottomRight" then
		y = math.Round( ScrH() * BOTTOM ) - size
	elseif corner == "topLeft" and IsValid( weapon ) and weapon:GetClass() == "gmod_tool" and GetConVar( "gmod_drawhelp" ):GetBool() then
		-- The tool gun writes its instructions here.
		y = weapon.ToolNameHeight + weapon.InfoBoxHeight
	end
	drawPlayer( ply, isRight and TURN or -TURN, isRight and ScrW() - size or 0, y, size )
end )
