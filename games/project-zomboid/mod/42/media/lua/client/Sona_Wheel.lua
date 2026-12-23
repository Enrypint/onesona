-- The wheel that switches the avatar's toggles during the game.

require "PZAPI/ModOptions"
require "ISUI/ISEmoteRadialMenu"

local options = PZAPI.ModOptions:create("Sona", getText("UI_Sona_Tab"))
local key = options:addKeyBind("wheel", getText("UI_Sona_Wheel"), Keyboard.KEY_K, getText("UI_Sona_Wheel_Tip"))

local function toggles()
	local wearing = sonaState and sonaState().wearing
	return wearing and wearing.toggles or {}
end

local function open(player)
	local menu = getPlayerRadialMenu(0)
	menu:clear()
	for _, toggle in ipairs(toggles()) do
		local icon = getTexture(toggle.on and "media/ui/emotes/yes.png" or "media/ui/emotes/no.png")
		menu:addSlice(toggle.name, icon, sonaToggle, toggle.name, not toggle.on)
	end
	if menu:isEmpty() then
		player:setHaloNote(getText("UI_Sona_Wheel_Empty"))
	else
		menu:center()
		menu:addToUIManager()
	end
end

local function pressed(code)
	local player = getSpecificPlayer(0)
	if code ~= key:getValue() or not player or player:isDead() then return end
	local menu = getPlayerRadialMenu(0)
	if menu:isReallyVisible() then
		menu:removeFromUIManager()
	else
		open(player)
	end
end

-- The game reports keys as pressed when they are let go. Its other wheels close then, unless the player wants otherwise.
local function released(code)
	if code == key:getValue() and getSpecificPlayer(0) and not getCore():getOptionRadialMenuKeyToggle() then
		getPlayerRadialMenu(0):removeFromUIManager()
	end
end

Events.OnGameStart.Add(function()
	Events.OnKeyStartPressed.Add(pressed)
	Events.OnKeyPressed.Add(released)
end)
