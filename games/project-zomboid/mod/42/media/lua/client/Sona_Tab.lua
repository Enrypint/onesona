-- The "Sona" tab in the window with the character's info, skills and health.

require "ISUI/ISPanelJoypad"
require "XpSystem/ISUI/ISCharacterInfoWindow"

local TEXT_HEIGHT = getTextManager():getFontHeight(UIFont.Small)
local ROW_HEIGHT = TEXT_HEIGHT + 6
local SPACING = 10
local CONTROL_WIDTH = 260
local TEXTURE_SIZES = { 512, 1024, 2048, 4096 }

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
	self.avatar = self:addCombo("Avatar", "avatar")
	self.status = self:addText()
	self.toggles = self:addTicks("Toggles", function(_, index, on)
		sonaToggle(self.toggles:getOptionData(index), on)
	end)
	self.bodyHeight = self:addCombo("Height", "height", { { "Height_Own", "own" }, { "Height_Game", "game" } })
	self.world = self:addTick("World", "games.project-zomboid.world")
	self.worldRate = self:addSlider("Quality", "games.project-zomboid.worldRate", 15, 120, 15)
	self.dolls = self:addTick("Dolls", "games.project-zomboid.dolls")
	self.dollRate = self:addSlider("Quality", "games.project-zomboid.dollRate", 15, 120, 15)
	self.doll = self:addCombo("Doll", function(corner)
		sonaSet("games.project-zomboid.doll", corner ~= "")
		if corner ~= "" then sonaSet("games.project-zomboid.dollCorner", corner) end
	end, {
		{ "Doll_Off", "" }, { "Doll_TopLeft", "topLeft" }, { "Doll_TopRight", "topRight" },
		{ "Doll_BottomLeft", "bottomLeft" }, { "Doll_BottomRight", "bottomRight" },
	})
	self.dollSize = self:addSlider("Doll_Size", "games.project-zomboid.dollSize", 15, 45, 5)
	self.maxTexture = self:addCombo("Textures", "maxTexture")
	for _, size in ipairs(TEXTURE_SIZES) do
		self.maxTexture:addOptionWithData(getText("UI_Sona_Pixels", tostring(size)), size)
	end
	self.volume = self:addSlider("Volume", "volume", 0, 1, 0.05)
	self.others = self:addTick("Others", "showOthers")
	self.relay = self:addEntry("Relay", "relay")
	self.network = self:addText()
	local restart = ISButton:new(0, 0, CONTROL_WIDTH, ROW_HEIGHT, getText("UI_Sona_Restart"), self, function() sonaRestart() end)
	self:addRow(nil, restart)
	self:layOut()
end

function SonaTab:addRow(label, control)
	control:initialise()
	self:addChild(control)
	self:insertNewLineOfButtons(control)
	table.insert(self.rows, { label = label and getText("UI_Sona_" .. label) or "", control = control })
	return control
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
	return self:addRow(label, combo)
end

function SonaTab:addTicks(label, changed)
	local ticks = ISTickBox:new(0, 0, CONTROL_WIDTH, ROW_HEIGHT, "", self, changed)
	ticks.autoWidth = true
	return self:addRow(label, ticks)
end

function SonaTab:addTick(label, setting)
	local tick = self:addTicks(nil, function(_, _, on) sonaSet(setting, on) end)
	tick:addOption(getText("UI_Sona_" .. label))
	return tick
end

function SonaTab:addSlider(label, setting, least, most, step)
	local slider = ISSliderPanel:new(0, 0, CONTROL_WIDTH, ROW_HEIGHT, self, function(_, value) sonaSet(setting, value) end)
	slider:setValues(least, most, step, step, true)
	slider.doToolTip = false
	return self:addRow(label, slider)
end

function SonaTab:addEntry(label, setting)
	local entry = ISTextEntryBox:new("", 0, 0, CONTROL_WIDTH, ROW_HEIGHT)
	entry.onCommandEntered = function(box) sonaSet(setting, box:getText()) end
	entry.onLostFocus = entry.onCommandEntered
	return self:addRow(label, entry)
end

-- A line of text among the controls.
function SonaTab:addText()
	local line = { text = "" }
	table.insert(self.rows, { label = "", line = line })
	return line
end

function SonaTab:layOut()
	local labels = 0
	for _, row in ipairs(self.rows) do
		labels = math.max(labels, getTextManager():MeasureStringX(UIFont.Small, row.label))
	end
	local x, y = SPACING * 2 + labels, SPACING
	local width = CONTROL_WIDTH
	for _, row in ipairs(self.rows) do
		row.y = y
		if row.line then
			width = math.max(width, getTextManager():MeasureStringX(UIFont.Small, row.line.text))
			y = y + TEXT_HEIGHT + SPACING
		elseif row.control:getIsVisible() then
			row.control:setX(x)
			row.control:setY(y)
			width = math.max(width, row.control:getWidth())
			y = y + row.control:getHeight() + SPACING
		end
	end
	self.controlsX = x
	self.contentWidth = x + width + SPACING
	self.contentHeight = y
end

function SonaTab:refresh(state)
	local settings = state.settings
	if settings then
		self.avatar:clear()
		self.avatar:addOptionWithData(getText("UI_Sona_Survivor"), "")
		for _, avatar in ipairs(state.avatars) do
			self.avatar:addOptionWithData(avatar.name .. " (" .. avatar.id .. ")", avatar.id, avatar.error)
		end
		self.avatar:setSelectedData(settings.avatar)
		self.toggles:clearOptions()
		for i, toggle in ipairs(state.wearing and state.wearing.toggles or {}) do
			self.toggles:addOption(toggle.name, toggle.name)
			self.toggles:setSelected(i, toggle.on)
		end
		self.toggles:setVisible(self.toggles:getOptionCount() > 0)
		local options = settings.games["project-zomboid"]
		self.bodyHeight:setSelectedData(settings.height)
		self.doll:setSelectedData(options.doll and options.dollCorner or "")
		self.maxTexture:setSelectedData(settings.maxTexture)
		self.world:setSelected(1, options.world)
		self.dolls:setSelected(1, options.dolls)
		self.others:setSelected(1, settings.showOthers)
		local values = {
			[self.worldRate] = options.worldRate, [self.dollRate] = options.dollRate, [self.dollSize] = options.dollSize,
			[self.volume] = settings.volume,
		}
		for slider, value in pairs(values) do
			if not slider.dragInside then
				slider:setCurrentValue(value, true)
			end
		end
		if not self.relay:isFocused() then
			self.relay:setText(settings.relay)
		end
	end
	self.status.text = self:describe(state)
	self.network.text = settings and self:describeNetwork(state) or ""
	self:layOut()
end

function SonaTab:describe(state)
	if state.failed then return getText("UI_Sona_Status_Failed", state.failed) end
	if not state.settings then return getText("UI_Sona_Status_Starting") end
	if not state.hooked then return getText("UI_Sona_Status_NoHooks") end
	if #state.avatars == 0 then return getText("UI_Sona_Status_Empty", state.folder) end
	local wearing = state.wearing
	if not wearing then return getText("UI_Sona_Status_None") end
	if wearing.status == "failed" then return getText("UI_Sona_Status_Broken", wearing.reason) end
	if wearing.status == "loading" then return getText("UI_Sona_Status_Loading") end
	return getText("UI_Sona_Status_Ready", wearing.name)
end

function SonaTab:describeNetwork(state)
	if not isClient() then return getText("UI_Sona_Network_Alone") end
	if not state.steam then return getText("UI_Sona_Network_NoSteam") end
	if state.settings.relay == "" then return getText("UI_Sona_Network_NoRelay") end
	return getText("UI_Sona_Network_" .. state.network)
end

function SonaTab:prerender()
	ISPanelJoypad.prerender(self)
	local state = sonaState()
	if state ~= self.state then
		self.state = state
		self:refresh(state)
	end
end

function SonaTab:render()
	for _, row in ipairs(self.rows) do
		if row.line then
			self:drawText(row.line.text, self.controlsX, row.y, 1, 1, 1, 0.5, UIFont.Small)
		elseif row.control:getIsVisible() then
			self:drawTextRight(row.label, self.controlsX - SPACING, row.y + 3, 1, 1, 1, 1, UIFont.Small)
		end
	end
	self:setWidthAndParentWidth(math.max(self.width, self.contentWidth))
	self:setHeightAndParentHeight(self.contentHeight)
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

local createChildren = ISCharacterInfoWindow.createChildren
function ISCharacterInfoWindow:createChildren()
	createChildren(self)
	-- The avatar belongs to the first player. Others at the same computer stay survivors.
	if self.playerNum ~= 0 then return end
	local tab = (sonaState and SonaTab or MissingLoader):new(0, 8, self.width, self.height - 8, self.playerNum)
	tab:initialise()
	self.panel:addView(getText("UI_Sona_Tab"), tab)
end
