-- The "Sona" tab in the window with the character's info, skills and health. The character stands on the left. On the right are the
-- avatar and what it wears, or the settings.

require "ISUI/ISPanelJoypad"
require "ISUI/ISUI3DModel"
require "XpSystem/ISUI/ISCharacterInfoWindow"
require "XpSystem/ISUI/ISCharacterScreen"

local TEXT_HEIGHT = getTextManager():getFontHeight(UIFont.Small)
local ROW_HEIGHT = TEXT_HEIGHT + 6
local SPACING = 10
local CONTROL_WIDTH = 260
-- As large as the character is on the game's own page.
local PORTRAIT_WIDTH, PORTRAIT_HEIGHT = 128, 256
-- Toggles stand in columns, and a column gets longer only when all are full.
local COLUMNS, COLUMN_LENGTH = 3, 9
local TEXTURE_SIZES = { 512, 1024, 2048, 4096 }

local function percent(value) return math.floor(value * 100 + 0.5) .. "%" end
local function perScreen(value) return math.floor(value + 0.5) .. "%" end
local function perSecond(value)
	return value == 0 and getText("UI_Sona_Off") or getText("UI_Sona_PerSecond", tostring(math.floor(value + 0.5)))
end

local SonaTab = ISPanelJoypad:derive("SonaTab")

function SonaTab:new(x, y, width, height, playerNum)
	local o = ISPanelJoypad.new(self, x, y, width, height)
	o:noBackground()
	o.playerNum = playerNum
	o.rows = {}
	o.infoText = getText("UI_Sona_Info")
	return o
end

function SonaTab:createChildren()
	ISPanelJoypad.createChildren(self)
	self.portrait = ISUI3DModel:new(SPACING + 2, SPACING + 2, PORTRAIT_WIDTH, PORTRAIT_HEIGHT)
	self:addChild(self.portrait)
	self.portrait:setState("idle")
	self.portrait:setDirection(IsoDirections.S)
	self.portrait:setIsometric(false)
	self.portrait:setAnimateWhilePaused(true)
	self.portrait:setCharacter(getSpecificPlayer(self.playerNum))
	self.background = getTexture("media/ui/avatarBackgroundWhite.png")
	local below = self.portrait:getBottom() + SPACING
	self.turn = ISButton:new(SPACING, below, PORTRAIT_WIDTH + 4, ROW_HEIGHT, "", self, function()
		self:openPage(self.page == "avatar" and "settings" or "avatar")
	end)
	self:addChild(self.turn)

	self.building = "avatar"
	self.avatar = self:addCombo("Avatar", "avatar")
	self.status = self:addText()
	self.toggles = {}
	for i = 1, COLUMNS do
		self.toggles[i] = self:newTicks(function(_, index, on, _, _, ticks) sonaToggle(ticks:getOptionData(index), on) end)
	end
	self.toggleRow = self:addRow("Toggles", self.toggles)
	self.online = self:addTick("Relay", "online")
	self.network = self:addText()

	self.building = "settings"
	self.bodyHeight = self:addCombo("Height", "height", { { "Height_Own", "own" }, { "Height_Game", "game" } })
	self.size = self:addSlider("Size", "body.size", 0.5, 2, 0.05, percent)
	self.head = self:addSlider("Head", "body.head", 0.5, 2, 0.05, percent)
	self.swing = self:addSlider("Swing", "body.swing", 0, 1, 0.05, percent)
	self.worldRate = self:addRate("World", "world", "worldRate")
	self.dollRate = self:addRate("Dolls", "dolls", "dollRate")
	self.doll = self:addCombo("Doll", function(corner)
		sonaSet("games.project-zomboid.doll", corner ~= "")
		if corner ~= "" then sonaSet("games.project-zomboid.dollCorner", corner) end
	end, {
		{ "Off", "" }, { "Doll_TopLeft", "topLeft" }, { "Doll_TopRight", "topRight" },
		{ "Doll_BottomLeft", "bottomLeft" }, { "Doll_BottomRight", "bottomRight" },
	})
	self.dollSize = self:addSlider("Doll_Size", "games.project-zomboid.dollSize", 15, 80, 5, perScreen)
	self.maxTexture = self:addCombo("Textures", "maxTexture")
	for _, size in ipairs(TEXTURE_SIZES) do
		self.maxTexture:addOptionWithData(getText("UI_Sona_Pixels", tostring(size)), size)
	end
	self.volume = self:addSlider("Volume", "volume", 0, 1, 0.05, percent)
	self.microphone = self:addTick("Microphone", "microphone")
	self.others = self:addTick("Others", "showOthers")
	local restart = ISButton:new(0, 0, CONTROL_WIDTH, ROW_HEIGHT, getText("UI_Sona_Restart"), self, function() sonaRestart() end)
	self:addRow(nil, { restart })
	self:openPage("avatar")
end

function SonaTab:openPage(page)
	self.page = page
	self.turn:setTitle(getText(page == "avatar" and "UI_Sona_Settings" or "UI_Sona_Avatar"))
	self:layOut()
end

function SonaTab:addRow(label, controls)
	local row = { page = self.building, label = label and getText("UI_Sona_" .. label) or "", controls = controls }
	for _, control in ipairs(controls) do
		control:initialise()
		self:addChild(control)
	end
	table.insert(self.rows, row)
	return row
end

-- `changed` is the name of a setting, or a function for the choice.
function SonaTab:addCombo(label, changed, choices)
	local combo = ISComboBox:new(0, 0, CONTROL_WIDTH, ROW_HEIGHT, self, function(_, box)
		local choice = box:getOptionData(box.selected)
		if type(changed) == "function" then changed(choice) else sonaSet(changed, choice) end
	end)
	for _, choice in ipairs(choices or {}) do
		combo:addOptionWithData(getText("UI_Sona_" .. choice[1]), choice[2])
	end
	self:addRow(label, { combo })
	return combo
end

function SonaTab:newTicks(changed)
	local ticks = ISTickBox:new(0, 0, 0, ROW_HEIGHT, "", self, changed)
	ticks.autoWidth = true
	return ticks
end

function SonaTab:addTick(label, setting)
	local tick = self:newTicks(function(_, _, on) sonaSet(setting, on) end)
	self:addRow(nil, { tick })
	tick:addOption(getText("UI_Sona_" .. label))
	return tick
end

-- `changed` is the name of a setting, or a function for the value. `show` writes the value next to the slider.
function SonaTab:addSlider(label, changed, least, most, step, show)
	local slider = ISSliderPanel:new(0, 0, CONTROL_WIDTH, ROW_HEIGHT, self, function(_, value)
		if type(changed) == "function" then changed(value) else sonaSet(changed, value) end
	end)
	slider:setValues(least, most, step, step, true)
	slider.doToolTip = false
	self:addRow(label, { slider }).show = show
	return slider
end

-- How often per second avatars move somewhere, or not at all.
function SonaTab:addRate(label, switch, rate)
	return self:addSlider(label, function(value)
		sonaSet("games.project-zomboid." .. switch, value > 0)
		if value > 0 then sonaSet("games.project-zomboid." .. rate, value) end
	end, 0, 120, 15, perSecond)
end

-- A line of text among the controls.
function SonaTab:addText()
	local line = { text = "" }
	table.insert(self.rows, { page = self.building, label = "", line = line })
	return line
end

function SonaTab:layOut()
	local labels = 0
	for _, row in ipairs(self.rows) do
		if row.page == self.page then
			labels = math.max(labels, getTextManager():MeasureStringX(UIFont.Small, row.label))
		end
	end
	local x, y = self.portrait:getRight() + SPACING * 2 + labels + SPACING, SPACING
	local right = x + CONTROL_WIDTH
	self.joypadButtonsY = {}
	self:insertNewLineOfButtons(self.turn)
	for _, row in ipairs(self.rows) do
		row.isShown = row.page == self.page and not row.isEmpty and not (row.line and row.line.text == "")
		row.y = y
		if row.line and row.isShown then
			right = math.max(right, x + getTextManager():MeasureStringX(UIFont.Small, row.line.text))
			y = y + TEXT_HEIGHT + SPACING
		end
		local at, bottom = x, y
		for _, control in ipairs(row.controls or {}) do
			control:setVisible(row.isShown)
			if row.isShown then
				control:setX(at)
				control:setY(y)
				at = control:getRight() + SPACING * 2
				right = math.max(right, control:getRight() + (row.show and SPACING * 6 or 0))
				bottom = math.max(bottom, control:getBottom() + SPACING)
			end
		end
		if row.controls and row.isShown then self:insertNewLineOfButtons(unpack(row.controls)) end
		y = bottom
	end
	self.controlsX = x
	self.contentWidth = right + SPACING
	self.contentHeight = math.max(y, self.turn:getBottom() + SPACING)
end

local function put(slider, value)
	if not slider.dragInside then slider:setCurrentValue(value, true) end
end

function SonaTab:showToggles(toggles)
	local length = math.max(COLUMN_LENGTH, math.ceil(#toggles / COLUMNS))
	for column, ticks in ipairs(self.toggles) do
		ticks:clearOptions()
		for i = (column - 1) * length + 1, math.min(column * length, #toggles) do
			ticks:addOption(toggles[i].name, toggles[i].name)
			ticks:setSelected(ticks:getOptionCount(), toggles[i].on)
		end
	end
	self.toggleRow.isEmpty = #toggles == 0
end

function SonaTab:refresh(state)
	local settings = state.settings
	if settings then
		self.avatar:clear()
		self.avatar:addOptionWithData(getText("UI_Sona_Survivor"), "")
		for _, avatar in ipairs(state.avatars) do
			self.avatar:addOptionWithData(avatar.name, avatar.id, avatar.error or table.concat(avatar.authors, ", "))
		end
		self.avatar:setSelectedData(settings.avatar)
		self:showToggles(state.wearing and state.wearing.toggles or {})
		local options = settings.games["project-zomboid"]
		self.bodyHeight:setSelectedData(settings.height)
		self.doll:setSelectedData(options.doll and options.dollCorner or "")
		self.maxTexture:setSelectedData(settings.maxTexture)
		self.microphone:setSelected(1, settings.microphone)
		self.others:setSelected(1, settings.showOthers)
		self.online:setSelected(1, settings.online)
		put(self.worldRate, options.world and options.worldRate or 0)
		put(self.dollRate, options.dolls and options.dollRate or 0)
		put(self.dollSize, options.dollSize)
		put(self.volume, settings.volume)
		put(self.size, state.body.size)
		put(self.head, state.body.head)
		put(self.swing, state.body.swing)
	end
	self.status.text = self:describe(state)
	self.network.text = settings and self:describeNetwork(state) or ""
	self:layOut()
end

-- What is wrong or not there yet. The picture says everything else.
function SonaTab:describe(state)
	if state.failed then return getText("UI_Sona_Status_Failed", state.failed) end
	if not state.settings then return getText("UI_Sona_Status_Starting") end
	if not state.hooked then return getText("UI_Sona_Status_NoHooks") end
	if #state.avatars == 0 then return getText("UI_Sona_Status_Empty", state.folder) end
	local wearing = state.wearing
	if wearing and wearing.status == "failed" then return getText("UI_Sona_Status_Broken", wearing.reason) end
	if wearing and wearing.status == "loading" then return getText("UI_Sona_Status_Loading") end
	if state.deaf then return getText("UI_Sona_Deaf") end
	return ""
end

-- Who sees the avatar.
function SonaTab:describeNetwork(state)
	if state.audience ~= "everybody" then return getText("UI_Sona_Audience_" .. state.audience) end
	if not isClient() then return getText("UI_Sona_Network_Alone") end
	if not state.steam then return getText("UI_Sona_Network_NoSteam") end
	return getText("UI_Sona_Network_" .. state.network)
end

function SonaTab:prerender()
	ISPanelJoypad.prerender(self)
	local state = sonaState()
	if state ~= self.state then
		self.state = state
		self:refresh(state)
	end
	local picture = self.portrait
	self:drawRectBorder(picture.x - 2, picture.y - 2, picture.width + 4, picture.height + 4, 1, 0.3, 0.3, 0.3)
	self:drawTextureScaled(self.background, picture.x, picture.y, picture.width, picture.height, 1, 0.4, 0.4, 0.4)
end

function SonaTab:render()
	for _, row in ipairs(self.rows) do
		if row.isShown and row.line then
			self:drawText(row.line.text, self.controlsX, row.y, 1, 1, 1, 0.5, UIFont.Small)
		elseif row.isShown then
			self:drawTextRight(row.label, self.controlsX - SPACING, row.y + 3, 1, 1, 1, 1, UIFont.Small)
			if row.show then
				local slider = row.controls[1]
				self:drawText(row.show(slider:getCurrentValue()), slider:getRight() + SPACING, row.y + 3, 1, 1, 1, 0.5, UIFont.Small)
			end
		end
	end
	self:setWidthAndParentWidth(math.max(self.width, self.contentWidth))
	-- The window counts its lower edge as part of the page.
	self:setHeightAndParentHeight(self.contentHeight + getPlayerInfoPanel(self.playerNum):resizeWidgetHeight())
end

function SonaTab:onGainJoypadFocus(joypadData)
	ISPanelJoypad.onGainJoypadFocus(self, joypadData)
	self.joypadIndexY = 1
	self.joypadIndex = 1
	self.joypadButtons = self.joypadButtonsY[1]
	self.joypadButtons[1]:setJoypadFocused(true)
end

function SonaTab:onLoseJoypadFocus(joypadData)
	ISPanelJoypad.onLoseJoypadFocus(self, joypadData)
	self:clearJoypadFocus(joypadData)
end

function SonaTab:onJoypadDown(button)
	if button == Joypad.LBumper or button == Joypad.RBumper then
		getPlayerInfoPanel(self.playerNum):onJoypadDown(button)
	elseif button == Joypad.BButton then
		getPlayerInfoPanel(self.playerNum):close()
	else
		ISPanelJoypad.onJoypadDown(self, button)
	end
end

-- Shown instead of the tab's controls when the player still has to set up ZombieBuddy.
local MissingLoader = ISPanel:derive("SonaMissingLoader")

function MissingLoader:render()
	local text = getText("UI_Sona_Status_NoLoader")
	self:drawText(text, SPACING, SPACING, 1, 1, 1, 1, UIFont.Small)
	self:setWidthAndParentWidth(math.max(self.width, getTextManager():MeasureStringX(UIFont.Small, text) + SPACING * 2))
	self:setHeightAndParentHeight(getTextManager():MeasureStringY(UIFont.Small, text) + SPACING * 2)
end

local createWindow = ISCharacterInfoWindow.createChildren
function ISCharacterInfoWindow:createChildren()
	createWindow(self)
	-- The avatar belongs to the first player. Others at the same computer stay survivors.
	if self.playerNum ~= 0 then return end
	local tab = (sonaState and SonaTab or MissingLoader):new(0, 8, self.width, self.height - 8, self.playerNum)
	tab:initialise()
	self.panel:addView(getText("UI_Sona_Tab"), tab)
end

if not sonaState then return end

-- The game's own page names the avatar below hair and beard, and leads to the tab.

local createPage = ISCharacterScreen.create
function ISCharacterScreen:create()
	createPage(self)
	if self.char ~= getSpecificPlayer(0) then return end
	local label = getTextManager():MeasureStringX(UIFont.Small, getText("UI_Sona_Avatar"))
	self.xOffset = math.max(self.xOffset, self.avatarX + self.avatarWidth + SPACING + 2 + label)
	self.sonaButton = ISButton:new(0, 0, self.hairButton.width, ROW_HEIGHT, getText("IGUI_PlayerStats_Change"), nil, function()
		getPlayerInfoPanel(0):toggleView(getText("UI_Sona_Tab"))
	end)
	self.sonaButton:initialise()
	self.sonaButton:instantiate()
	self.sonaButton.borderColor = { r = 1, g = 1, b = 1, a = 0.1 }
	self:addChild(self.sonaButton)
end

local renderPage = ISCharacterScreen.render
function ISCharacterScreen:render()
	renderPage(self)
	local button, last = self.sonaButton, self.literatureButton
	if not button then return end
	-- The last line moves down by one. With very large letters the page has no room for that.
	local y, wearing = last:getY(), sonaState().wearing
	local hasRoom = last:getBottom() + ROW_HEIGHT + SPACING <= self.avatarY + self.avatarHeight + SPACING
	button:setVisible(hasRoom)
	if not hasRoom then return end
	last:setY(y + ROW_HEIGHT + SPACING)
	local name = wearing and wearing.name or getText("UI_Sona_Survivor")
	local textY = y + (ROW_HEIGHT - TEXT_HEIGHT) / 2
	self:drawTextRight(getText("UI_Sona_Avatar"), self.xOffset, textY, 1, 1, 1, 1, UIFont.Small)
	self:drawText(name, self.xOffset + SPACING, textY, 1, 1, 1, 0.5, UIFont.Small)
	local width = getTextManager():MeasureStringX(UIFont.Small, name)
	button:setX(math.max(self.hairButton:getX(), self.xOffset + SPACING * 2 + width))
	button:setY(y)
	self:setWidthAndParentWidth(math.max(self.width, button:getRight() + SPACING + 1))
end

local listButtons = ISCharacterScreen.initJoypadButtons
function ISCharacterScreen:initJoypadButtons(joypadData)
	listButtons(self, joypadData)
	if self.sonaButton then table.insert(self.joypadButtonsY, { self.sonaButton }) end
end
