-- The keys: one opens the avatars, the other the game's wheel with the avatar's toggles and reactions.
-- The wheel stays open while the player chooses. The key closes it, or a click outside.

require "PZAPI/ModOptions"
require "ISUI/ISEmoteRadialMenu"

local options = PZAPI.ModOptions:create("Sona", getText("UI_Sona_Tab"))
local avatars = options:addKeyBind("avatars", getText("UI_Sona_Avatars"), Keyboard.KEY_F7, getText("UI_Sona_Avatars_Tip"))
local key = options:addKeyBind("wheel", getText("UI_Sona_Wheel"), Keyboard.KEY_K, getText("UI_Sona_Wheel_Tip"))

-- As many names as can be read around the wheel.
local PLACES = 10
-- Whoever lets go sooner wants the wheel to stay, in milliseconds.
local TAP = 250

local ICONS = {
	group = "media/ui/emotes/group.png", reactions = "media/ui/Traits/trait_talkative.png", back = "media/ui/emotes/back.png",
	more = "media/ui/emotes/moveout.png",
}

-- The places that the player went into, the page there, the state that is shown, and when the wheel was opened.
local path, page, shown, openedAt = {}, 0, nil, 0

local function wheel()
	local wearing = sonaState and sonaState().wearing
	return wearing and wearing.wheel or {}
end

local show

-- Clicks take the wheel away, so everything here brings it back.
local function go(change)
	return function()
		change()
		show()
	end
end

local function addSlice(menu, kind, name, change)
	menu:addSlice(name, getTexture(ICONS[kind] or kind), go(change))
	menu.slices[#menu.slices].isSona = true
end

function show()
	local menu, entries = getPlayerRadialMenu(0), wheel()
	for _, place in ipairs(path) do
		entries = entries[place] and entries[place].entries
		if not entries then
			path = {}
			return show()
		end
	end
	shown = sonaState()
	menu:clear()
	if #path > 0 then
		addSlice(menu, "back", getText("UI_Sona_Wheel_Back"), function() table.remove(path) page = 0 end)
	end
	local room = PLACES - math.min(#path, 1)
	if #entries > room then room = room - 1 end
	local pages = math.ceil(#entries / room)
	for i = page * room + 1, math.min((page + 1) * room, #entries) do
		local entry = entries[i]
		if entry.entries then
			local name = entry.name or getText("UI_Sona_Wheel_Reactions")
			addSlice(menu, entry.kind, name .. " >", function() table.insert(path, i) page = 0 end)
		else
			addSlice(menu, entry.on and "media/ui/emotes/yes.png" or "media/ui/emotes/no.png", entry.name, function()
				if entry.kind == "toggle" then sonaToggle(entry.name, not entry.on) else sonaPlay(entry.name) end
			end)
		end
	end
	if pages > 1 then
		addSlice(menu, "more", getText("UI_Sona_Wheel_More"), function() page = (page + 1) % pages end)
	end
	menu:center()
	if not menu:isReallyVisible() then menu:addToUIManager() end
end

local function open(player)
	if #wheel() == 0 then return player:setHaloNote(getText("UI_Sona_Wheel_Empty")) end
	path, page, openedAt = {}, 0, getTimestampMs()
	show()
end

local function close()
	getPlayerRadialMenu(0):removeFromUIManager()
end

local function pressed(code)
	local player = getSpecificPlayer(0)
	if not player or player:isDead() then return end
	if code == avatars:getValue() then getPlayerInfoPanel(0):toggleView(getText("UI_Sona_Tab")) end
	if code ~= key:getValue() then return end
	if getPlayerRadialMenu(0):isReallyVisible() then close() else open(player) end
end

-- The game reports keys as pressed when they are let go. Its other wheels close then, unless the player wants otherwise.
local function released(code)
	if code ~= key:getValue() or not getSpecificPlayer(0) or getCore():getOptionRadialMenuKeyToggle() then return end
	if getTimestampMs() - openedAt > TAP then close() end
end

-- What a click switched arrives a moment later. Another wheel of the game uses the same menu, so it may be open now.
local function follow()
	local menu = getPlayerRadialMenu(0)
	local isOurs = shown and menu and menu:isReallyVisible() and menu.slices[1] and menu.slices[1].isSona
	if isOurs and shown ~= sonaState() then show() end
end

Events.OnGameStart.Add(function()
	Events.OnKeyStartPressed.Add(pressed)
	Events.OnKeyPressed.Add(released)
	if sonaState then Events.OnTickEvenPaused.Add(follow) end
end)
