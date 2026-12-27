//=============================================================================
// SonaMenu: the avatar menu, the quick wheel, the keys for both, and the player's choices.
//=============================================================================
class SonaMenu extends P2EInteraction
	config(Sona);

const NOBODY = "-";                    // Chosen to play as the Dude.
const LOOK_FOR_NEWS = 2.0;             // Seconds between looks for a new conversion while the menu is open.
const NEWS_AHEAD = 10;                 // The converter may have run several times since.
const ROWS = 12;                       // Rows of the menu's lists.
const FIRST_F_KEY = 112;
const WHEEL_REACH = 40.0;              // How far the mouse moves before the wheel picks something.
const WHEEL_EDGE = 160.0;              // It can go back as quickly as it came.
const WHEEL_PLACES = 10;               // As many names as can be read in a circle.
const TAP = 0.25;                      // Who lets go of the key sooner wants the wheel to stay.
const PLACE_TOGGLE = 0;
const PLACE_REACTION = 1;
const PLACE_REACTIONS = 2;             // Leads to the reactions.
const PLACE_BACK = 3;
const PLACE_MORE = 4;
const DOLL_HEIGHT = 25.0;              // Dolls are small and near, so that no wall and no fog gets in between.
const DOLL_FOV = 30.0;                 // A narrow view keeps them straight in the corners.
const DOLL_TURN = 0.7;                 // How far they turn to the side, in radians.
const DOLL_ROOM = 0.4;                 // Half of a doll's width, tail included, as a share of its height.
const DOLL_EDGE = 0.04;                // Space above and below, as a share of the screen's height.
const DOLL_LARGEST = 45;
const DOLL_SMALLEST = 15;

var config string Worn;                // Id of the avatar. Empty until the player chooses one here.
var config float Volume;
var config bool bOwnHeight, bBystanders;
var config string DollCorner;          // One of Corners.
var config int DollSize;               // Percent of the screen's height.
var config int MenuKey, WheelKey;
var config array<string> Toggled;      // "id/toggle=1" for every toggle that was switched.

var SonaIndex Index;
var int IndexNumber;
var array<SonaAvatar> Loaded;
var array<int> bMissing;

var SonaWearer Me;                     // The player's character.
var bool bOpen, bWheel, bClicked;
var bool bWheelKey, bWheelStays;       // The key is down, and the wheel stays without it.
var bool bWheelUsed;                   // The player clicked, so letting go of the key only closes the wheel.
var bool bReactions;                   // The wheel shows them instead of the toggles.
var int WheelPage, WheelPages;
var float WheelSince;
var array<int> PlaceKind, PlaceNumber; // What is on the wheel, clockwise from the top.
var array<string> PlaceTitle;
var array<int> PlaceOn;
var int Binding;                       // Which key the next press sets: 1 menu, 2 wheel.
var int FirstRow;
var float WheelX, WheelY, SinceNews, Turned;
var SonaDoll Doll, CornerDoll;
var SonaOutfit DollOutfit;
var string Corners[5];
var float Unit, Margin;                // Size of a menu unit, and where the 1024 units wide menu starts.

var Font MenuFont;
var Texture CellTexture, FillTexture;
var Sound OpenSound, ClickSound;
var localized string TitleText, DudeText, TogglesText, HeightText, OwnText, GameText, VolumeText, BystandersText;
var localized string ReactionsText, BackText, MoreText, TurnOnText, TurnOffText, PlayText, OpenText, ClickText, RightText;
var localized string OnText, OffText, MenuKeyText, WheelKeyText, PressText, NoneText, DollText, SizeText, CornerText[5];

static function SonaMenu Of(PlayerController Player)
{
	local int i;

	if (Player == None || Viewport(Player.Player) == None)
		return None;
	for (i = 0; i < Player.Player.LocalInteractions.Length; i++)
		if (SonaMenu(Player.Player.LocalInteractions[i]) != None)
			return SonaMenu(Player.Player.LocalInteractions[i]);
	return SonaMenu(Player.Player.InteractionMaster.AddInteraction("Sona.SonaMenu", Player.Player));
}

//-----------------------------------------------------------------------------
// Avatars

event Initialized()
{
	Super.Initialized();
	IndexNumber = int(Localize("Sona", "Number", "SonaIndex"));
	Index = FindIndex(IndexNumber);
	if (Index == None)
	{
		Log("Sona: there are no avatars. Run sona-postal2 first.");
		return;
	}
	// The first time here, start with the choices made in other games.
	if (Volume < 0.0)
	{
		Volume = Index.Volume;
		bOwnHeight = Index.OwnHeight != 0;
	}
}

function SonaIndex FindIndex(int Number)
{
	return SonaIndex(DynamicLoadObject("SonaIndex" $ Number $ ".Index", class'SonaIndex', true));
}

// Takes in avatars that were converted while the game runs.
function LookForNews()
{
	local int i;
	local SonaIndex News;

	SinceNews = 0.0;
	for (i = NEWS_AHEAD; i > 0 && News == None; i--)
		News = FindIndex(IndexNumber + i);
	if (News == None)
		return;
	IndexNumber += i + 1;
	Index = News;
	Loaded.Length = 0;
	bMissing.Length = 0;
	ChangeAll();
}

function int Find(string Id)
{
	local int i;

	if (Id == "")
		Id = Index.Worn;
	for (i = 0; i < Index.Ids.Length; i++)
		if (Index.Ids[i] == Id)
			return i;
	return -1;
}

function SonaAvatar Load(int i)
{
	if (i < 0 || i >= Index.Ids.Length || (i < bMissing.Length && bMissing[i] != 0))
		return None;
	if (i >= Loaded.Length || Loaded[i] == None)
	{
		Loaded[i] = SonaAvatar(DynamicLoadObject(Index.Packages[i] $ ".Avatar", class'SonaAvatar', true));
		bMissing[i] = int(Loaded[i] == None);
	}
	return Loaded[i];
}

function SonaAvatar AvatarFor(SonaWearer Wearer)
{
	if (Index == None || (Wearer.bStranger && !bBystanders))
		return None;
	if (!Wearer.bStranger)
		return Load(Find(Worn));
	if (Wearer.StrangerId == "" || Find(Wearer.StrangerId) < 0)
		Wearer.StrangerId = Index.Ids[Rand(Index.Ids.Length)];
	return Load(Find(Wearer.StrangerId));
}

function ChangeAll()
{
	local SonaWearer Wearer;

	foreach PlayerOwner.DynamicActors(class'SonaWearer', Wearer)
		Wearer.Change();
	ShowDoll();
}

function ShowDoll()
{
	local SonaAvatar Avatar;

	DollOutfit = None;
	if (Doll != None)
		Doll.Destroy();
	Doll = None;
	if (Index != None)
		Avatar = Load(Find(Worn));
	if (!bOpen || Avatar == None)
		return;
	Doll = class'SonaDoll'.static.Make(PlayerOwner, Avatar);
	Doll.LoopAnim('s_base1');
	DollOutfit = new(None) class'SonaOutfit';
	DollOutfit.Wear(Avatar);
	RestoreToggles(DollOutfit);
}

//-----------------------------------------------------------------------------
// Toggles

function string ToggleKey(SonaAvatar Avatar, int Toggle)
{
	return Avatar.Id $ "/" $ Avatar.Toggles[Toggle] $ "=";
}

function RestoreToggles(SonaOutfit Outfit)
{
	local int i, j;
	local string Key;

	for (i = 0; i < Outfit.ToggleOn.Length; i++)
	{
		Key = ToggleKey(Outfit.Avatar, i);
		for (j = 0; j < Toggled.Length; j++)
			if (Left(Toggled[j], Len(Key)) == Key)
				Outfit.SetToggle(i, Mid(Toggled[j], Len(Key)) == "1");
	}
}

function SwitchToggle(SonaOutfit Outfit, int Toggle)
{
	local int i;
	local string Key;
	local bool bOn;

	bOn = Outfit.ToggleOn[Toggle] == 0;
	Key = ToggleKey(Outfit.Avatar, Toggle);
	for (i = 0; i < Toggled.Length; i++)
		if (Left(Toggled[i], Len(Key)) == Key)
			break;
	Toggled[i] = Key $ int(bOn);
	SaveConfig();
	Outfit.SetToggle(Toggle, bOn);
	if (DollOutfit != None && DollOutfit != Outfit)
		DollOutfit.SetToggle(Toggle, bOn);
	GetSoundActor().PlaySound(ClickSound);
}

// What the player wears right now.
function SonaOutfit Mine()
{
	if (Me == None)
		return None;
	return Me.Outfit;
}

//-----------------------------------------------------------------------------
// Input

function Open()
{
	if (bOpen || AreAnyRootWindowsRunning())
		return;
	bOpen = true;
	bWheel = false;
	LookForNews();
	ShowDoll();
	PauseGame();
	GetSoundActor().PlaySound(OpenSound);
}

function Close()
{
	bOpen = false;
	Binding = 0;
	ShowDoll();
	ResumeGame();
}

function bool KeyEvent(out EInputKey Key, out EInputAction Action, float Delta)
{
	if (bOpen)
		return MenuKeyEvent(Key, Action);
	if (Key == MenuKey && Action == IST_Press)
	{
		Open();
		return bOpen;
	}
	if (Key == WheelKey)
	{
		if (Action == IST_Release)
		{
			bWheelKey = false;
			ReleaseWheel();
		}
		else if (Action == IST_Press && !bWheelKey)
		{
			bWheelKey = true;
			if (bWheel)
				bWheel = false;
			else
				OpenWheel();
		}
		return Mine() != None;
	}
	return bWheel && WheelKeyEvent(Key, Action, Delta);
}

// Nothing of this reaches the game, so a click does not shoot.
function bool WheelKeyEvent(EInputKey Key, EInputAction Action, float Delta)
{
	if (Action == IST_Axis && Key == IK_MouseX)
		WheelX = FClamp(WheelX + Delta, -WHEEL_EDGE, WHEEL_EDGE);
	else if (Action == IST_Axis && Key == IK_MouseY)
		WheelY = FClamp(WheelY + Delta, -WHEEL_EDGE, WHEEL_EDGE);
	else if (Key == IK_LeftMouse)
	{
		if (Action == IST_Press)
			PressWheel();
	}
	else if (Key == IK_RightMouse)
	{
		if (Action == IST_Press && !LeaveReactions())
			bWheel = false;
	}
	else if (Key == IK_MouseWheelUp || Key == IK_MouseWheelDown)
	{
		if (Action == IST_Press && Key == IK_MouseWheelUp)
			WheelPage += WheelPages - 1;
		else if (Action == IST_Press)
			WheelPage++;
	}
	else if (Key == IK_Escape)
	{
		if (Action == IST_Press)
			bWheel = false;
	}
	else
		return false;
	return true;
}

//-----------------------------------------------------------------------------
// The wheel

function OpenWheel()
{
	bReactions = false;
	WheelPage = 0;
	FillWheel();
	if (PlaceKind.Length == 0)
		return;
	bWheel = true;
	bWheelStays = false;
	bWheelUsed = false;
	WheelSince = PlayerOwner.Level.TimeSeconds;
	WheelX = 0.0;
	WheelY = 0.0;
}

function AddPlace(int Kind, int Number, string Title, optional bool bOn)
{
	local int i;

	i = PlaceKind.Length;
	PlaceKind[i] = Kind;
	PlaceNumber[i] = Number;
	PlaceTitle[i] = Title;
	PlaceOn[i] = int(bOn);
}

function FillWheel()
{
	local int i, Count, Room;
	local SonaOutfit Outfit;

	PlaceKind.Length = 0;
	Outfit = Mine();
	if (Outfit == None)
		return;
	Room = WHEEL_PLACES - int(bReactions);
	Count = Outfit.Avatar.Reactions.Length;
	if (!bReactions)
		Count = Outfit.ToggleOn.Length + Min(Count, 1);
	if (Count > Room)
		Room--;
	WheelPages = Max((Count + Room - 1) / Room, 1);
	WheelPage = WheelPage % WheelPages;
	if (bReactions)
		AddPlace(PLACE_BACK, 0, BackText);
	for (i = WheelPage * Room; i < Min((WheelPage + 1) * Room, Count); i++)
	{
		if (bReactions)
			AddPlace(PLACE_REACTION, i, Outfit.Avatar.Reactions[i], Outfit.Lasts(i) && Outfit.ReactionLeft[i] > 0.0);
		else if (i < Outfit.ToggleOn.Length)
			AddPlace(PLACE_TOGGLE, i, Outfit.Avatar.Toggles[i], Outfit.ToggleOn[i] != 0);
		else
			AddPlace(PLACE_REACTIONS, 0, ReactionsText @ ">");
	}
	if (WheelPages > 1)
		AddPlace(PLACE_MORE, 0, MoreText);
}

function bool LeaveReactions()
{
	if (!bReactions)
		return false;
	bReactions = false;
	WheelPage = 0;
	WheelX = 0.0;
	WheelY = 0.0;
	return true;
}

// Does what the wheel points at. Returns whether that leads to other places.
function bool PressWheel()
{
	local int Choice;

	bWheelUsed = true;
	Choice = WheelChoice();
	if (Choice < 0)
		return false;
	switch (PlaceKind[Choice])
	{
		case PLACE_TOGGLE:
			SwitchToggle(Mine(), PlaceNumber[Choice]);
			return false;
		case PLACE_REACTION:
			Me.Say(Mine().Play(PlaceNumber[Choice]));
			return false;
		case PLACE_REACTIONS:
			bReactions = true;
			WheelPage = 0;
			WheelX = 0.0;
			WheelY = 0.0;
			break;
		case PLACE_BACK:
			LeaveReactions();
			break;
		case PLACE_MORE:
			WheelPage++;
			break;
	}
	GetSoundActor().PlaySound(ClickSound);
	return true;
}

function ReleaseWheel()
{
	if (!bWheel || bWheelStays)
		return;
	bWheelStays = !bWheelUsed && WheelChoice() < 0 && PlayerOwner.Level.TimeSeconds - WheelSince < TAP;
	// Who lets go on a way to somewhere else wants to go there.
	if (!bWheelStays && !bWheelUsed)
		bWheelStays = PressWheel();
	bWheel = bWheelStays;
}

function bool MenuKeyEvent(EInputKey Key, EInputAction Action)
{
	if (Action == IST_Press && Binding != 0)
	{
		if (Binding == 1 && Key != IK_Escape && Key != IK_LeftMouse)
			MenuKey = Key;
		else if (Key != IK_Escape && Key != IK_LeftMouse)
			WheelKey = Key;
		Binding = 0;
		SaveConfig();
	}
	else if (Action == IST_Press && (Key == IK_Escape || Key == MenuKey))
		Close();
	else if (Action == IST_Release && Key == IK_LeftMouse)
		bClicked = true;
	else if (Action == IST_Press && Key == IK_MouseWheelUp)
		FirstRow = Max(FirstRow - 1, 0);
	else if (Action == IST_Press && Key == IK_MouseWheelDown)
		FirstRow = Clamp(FirstRow + 1, 0, Max(Index.Ids.Length + 1 - ROWS, 0));
	return true;
}

// The place that the mouse was moved to, starting at the top and going clockwise.
function int WheelChoice()
{
	local int Count;
	local vector Pointer;
	local rotator Angle;

	FillWheel();
	Pointer.X = WheelY;
	Pointer.Y = WheelX;
	Count = PlaceKind.Length;
	if (Count == 0 || VSize(Pointer) < WHEEL_REACH)
		return -1;
	Angle = rotator(Pointer);
	return int((Angle.Yaw & 65535) / 65536.0 * Count + 0.5) % Count;
}

event Tick(float Delta)
{
	Super.Tick(Delta);
	if (Me != None && Me.bDeleteMe)
		Me = None;
	if (IsCornerDollWanted() && (CornerDoll == None || CornerDoll.Avatar != Mine().Avatar))
	{
		DropCornerDoll();
		CornerDoll = class'SonaDoll'.static.Make(PlayerOwner, Mine().Avatar);
	}
	if (!bOpen)
		return;
	// Quitting to the main menu closes this one.
	if (PlayerOwner == None || AreAnyRootWindowsRunning())
	{
		Close();
		return;
	}
	Turned += Delta;
	SinceNews += Delta;
	if (SinceNews > LOOK_FOR_NEWS)
		LookForNews();
	if (DollOutfit != None)
	{
		DollOutfit.Advance(Delta, Doll);
		DollOutfit.Dress(Doll, 0);
		DollOutfit.Dress(Doll.HeadDoll, 1);
	}
}

event NotifyLevelChanged(string OldL, string NewL)
{
	Me = None;
	Doll = None;
	CornerDoll = None;
	DollOutfit = None;
	bOpen = false;
	bWheel = false;
}

//-----------------------------------------------------------------------------
// Drawing

// The weapon has moved for this frame, so now its arms can follow.
function PreRender(Canvas C)
{
	if (Me == None)
		return;
	if (Me.Arms != None)
		Me.Arms.Follow();
	if (Me.Leg != None)
		Me.Leg.Follow();
}

function PostRender(Canvas C)
{
	if (CornerDoll != None && IsCornerDollWanted())
		DrawCornerDoll(C);
	if (!bOpen && !bWheel)
		return;
	Unit = C.ClipY / 768.0;
	Margin = (C.ClipX - 1024.0 * Unit) / 2.0;
	C.Style = 5; // STY_Alpha
	C.Font = MenuFont;
	if (bWheel)
		DrawWheel(C);
	else
		DrawMenu(C);
	bClicked = false;
	ResetCanvasFontScale(C);
}

function DrawWheel(Canvas C)
{
	local int i, Count, Choice;
	local float Angle;
	local string Title;

	Choice = WheelChoice();
	Count = PlaceKind.Length;
	for (i = 0; i < Count; i++)
	{
		Angle = 2.0 * PI * i / Count;
		Cell(C, 412.0 + 300.0 * Sin(Angle), 364.0 - 240.0 * Cos(Angle), 200.0, PlaceTitle[i], PlaceOn[i] != 0, i == Choice);
	}
	if (bReactions)
		Title = ReactionsText;
	if (WheelPages > 1)
		Title = Title @ (WheelPage + 1) @ "/" @ WheelPages;
	Write(C, 312.0, 84.0, 400.0, 14.0, Title);
	if (Choice >= 0)
		Write(C, 312.0, 652.0, 400.0, 14.0, WheelEffect(Choice));
	if (bReactions)
		Write(C, 312.0, 680.0, 400.0, 11.0, RightText);
	else if (!bWheelStays && !bWheelUsed)
		Write(C, 312.0, 680.0, 400.0, 11.0, ClickText);
}

// What a click does.
function string WheelEffect(int Choice)
{
	switch (PlaceKind[Choice])
	{
		case PLACE_REACTIONS: return OpenText;
		case PLACE_BACK: return BackText;
		case PLACE_MORE: return MoreText;
	}
	if (PlaceOn[Choice] != 0)
		return TurnOffText;
	if (PlaceKind[Choice] == PLACE_REACTION)
		return PlayText;
	return TurnOnText;
}

function DrawMenu(Canvas C)
{
	local int i, Row;
	local bool bWorn;

	Fill(C, 32.0, 32.0, 960.0, 704.0, 170);
	Write(C, 32.0, 44.0, 960.0, 26.0, TitleText);
	if (Index == None)
	{
		Write(C, 32.0, 360.0, 960.0, 16.0, NoneText);
		return;
	}

	for (Row = 0; Row < ROWS && FirstRow + Row <= Index.Ids.Length; Row++)
	{
		i = FirstRow + Row - 1;
		bWorn = i == Find(Worn);
		if (i < 0 && Cell(C, 56.0, 104.0 + Row * 50.0, 280.0, DudeText, bWorn, false))
			Choose(NOBODY);
		else if (i >= 0 && Cell(C, 56.0, 104.0 + Row * 50.0, 280.0, Index.Titles[i], bWorn, false))
			Choose(Index.Ids[i]);
	}

	if (DollOutfit != None)
	{
		DrawDoll(C, Doll, Margin + 512.0 * Unit, 390.0 * Unit, 280.0 * Unit, DOLL_TURN * Sin(Turned));
		Write(C, 688.0, 104.0, 280.0, 14.0, TogglesText);
		for (i = 0; i < DollOutfit.ToggleOn.Length && i < ROWS; i++)
			if (Cell(C, 688.0, 134.0 + i * 46.0, 280.0, DollOutfit.Avatar.Toggles[i], DollOutfit.ToggleOn[i] != 0, false))
				SwitchShown(i);
	}
	DrawSettings(C);
}

// Pausing keeps the character from noticing, so both it and the doll change here.
function SwitchShown(int Toggle)
{
	if (Mine() != None && Mine().Avatar == DollOutfit.Avatar)
		SwitchToggle(Mine(), Toggle);
	else
		SwitchToggle(DollOutfit, Toggle);
}

function DrawSettings(Canvas C)
{
	local bool bChanged;

	if (Cell(C, 362.0, 402.0, 300.0, DollText $ ":" @ CornerText[Corner()], true, false))
	{
		DollCorner = Corners[(Corner() + 1) % ArrayCount(Corners)];
		bChanged = true;
	}
	if (Cell(C, 362.0, 448.0, 300.0, SizeText $ ":" @ DollSize $ "%", true, false))
	{
		DollSize += 5;
		if (DollSize > DOLL_LARGEST)
			DollSize = DOLL_SMALLEST;
		bChanged = true;
	}
	if (Cell(C, 362.0, 494.0, 300.0, HeightText $ ":" @ Either(bOwnHeight, OwnText, GameText), true, false))
	{
		bOwnHeight = !bOwnHeight;
		bChanged = true;
	}
	if (Cell(C, 362.0, 540.0, 300.0, VolumeText $ ":" @ int(Volume * 100.0 + 0.5) $ "%", true, false))
	{
		Volume += 0.1;
		if (Volume > 1.05)
			Volume = 0.0;
		bChanged = true;
	}
	if (Cell(C, 362.0, 586.0, 300.0, BystandersText $ ":" @ Either(bBystanders, OnText, OffText), true, false))
	{
		bBystanders = !bBystanders;
		bChanged = true;
	}
	if (Cell(C, 362.0, 632.0, 300.0, MenuKeyText $ ":" @ Either(Binding == 1, PressText, KeyName(MenuKey)), true, false))
		Binding = 1;
	if (Cell(C, 362.0, 678.0, 300.0, WheelKeyText $ ":" @ Either(Binding == 2, PressText, KeyName(WheelKey)), true, false))
		Binding = 2;
	if (!bChanged)
		return;
	// New characters read the class, not this object.
	default.bBystanders = bBystanders;
	SaveConfig();
	ChangeAll();
}

// The number of the chosen corner in Corners.
function int Corner()
{
	local int i;

	for (i = ArrayCount(Corners) - 1; i > 0; i--)
		if (Corners[i] ~= DollCorner)
			break;
	return i;
}

// The doll shows the player to himself, so it is only there while he sees through his own eyes.
function bool IsCornerDollWanted()
{
	return Corner() > 0 && !bOpen && Mine() != None && Me.Body.Health > 0 && PlayerOwner.ViewTarget == Me.Body
		&& !PlayerOwner.bBehindView && PlayerOwner.CurrentScreen == None && PlayerOwner.HudViewState > 0
		&& PlayerOwner.MyHud != None && !PlayerOwner.MyHud.bHideHud && !AreAnyRootWindowsRunning();
}

function DropCornerDoll()
{
	if (CornerDoll != None)
		CornerDoll.Destroy();
	CornerDoll = None;
}

function DrawCornerDoll(Canvas C)
{
	local float X, Y, Height, Turn;

	Height = C.ClipY * DollSize / 100.0;
	X = Height * DOLL_ROOM;
	Y = C.ClipY * (1.0 - DOLL_EDGE);
	Turn = DOLL_TURN;
	if (Right(DollCorner, 5) ~= "Right")
	{
		X = C.ClipX - X;
		Turn = -Turn;
	}
	if (Left(DollCorner, 3) ~= "top")
		Y = C.ClipY * DOLL_EDGE + Height;
	Mine().Dress(CornerDoll, 0);
	Mine().Dress(CornerDoll.HeadDoll, 1);
	DrawDoll(C, CornerDoll, X, Y, Height, Turn, Me.Body);
}

// X and Y are where the feet stand and Height is the size, all in pixels.
function DrawDoll(Canvas C, SonaDoll Figure, float X, float Y, float Height, float Turn, optional P2MoCapPawn Body)
{
	local vector Eye, Ahead, Side, Up, Front;
	local rotator View;
	local float Pixel;

	C.GetCameraLocation(Eye, View);
	GetAxes(View, Ahead, Side, Up);
	Pixel = DOLL_HEIGHT / Height;
	Eye += Ahead * (C.ClipX / 2.0 / Tan(DOLL_FOV / 360.0 * PI) * Pixel);
	Eye += Side * ((X - C.ClipX / 2.0) * Pixel) + Up * ((C.ClipY / 2.0 - Y) * Pixel);
	Front = Side * Sin(Turn) - Ahead * Cos(Turn);
	Figure.Stand(Eye, OrthoRotation(Front, Up cross Front, Up), DOLL_HEIGHT / Figure.Tall, Body);
	C.DrawActor(Figure, false, true, DOLL_FOV);
}

function Choose(string Id)
{
	Worn = Id;
	SaveConfig();
	GetSoundActor().PlaySound(ClickSound);
	ChangeAll();
}

// A button in the look of the weapon selector. Returns whether it was clicked.
function bool Cell(Canvas C, float X, float Y, float Width, string Text, bool bOn, bool bPicked)
{
	local float MouseX, MouseY;

	MouseX = (ViewportOwner.WindowsMouseX - Margin) / Unit;
	MouseY = ViewportOwner.WindowsMouseY / Unit;
	bPicked = bPicked || (bOpen && MouseX >= X && MouseX < X + Width && MouseY >= Y && MouseY < Y + 38.0);
	C.SetDrawColor(255, 40, 40, 255);
	C.SetPos(Margin + X * Unit, Y * Unit);
	C.DrawTile(CellTexture, Width * Unit, 38.0 * Unit, 0, 0, CellTexture.USize, CellTexture.VSize);
	if (!bOn)
		Fill(C, X, Y, Width, 38.0, 140);
	if (bPicked)
		Fill(C, X, Y, 6.0, 38.0, 255, 255);
	Write(C, X, Y + 8.0, Width, 14.0, Text);
	return bPicked && bClicked;
}

function Fill(Canvas C, float X, float Y, float Width, float Height, byte Alpha, optional byte White)
{
	C.SetDrawColor(White, White, White, Alpha);
	C.SetPos(Margin + X * Unit, Y * Unit);
	C.DrawTile(FillTexture, Width * Unit, Height * Unit, 0, 0, FillTexture.USize, FillTexture.VSize);
}

// Text in the middle of a space, in points.
function Write(Canvas C, float X, float Y, float Width, float Size, string Text)
{
	local float Long, High;

	C.FontScaleX = Size / 36.0 * Unit;
	C.FontScaleY = C.FontScaleX;
	C.TextSize(Text, Long, High);
	C.SetDrawColor(255, 255, 255, 255);
	C.SetPos(Margin + X * Unit + FMax(Width * Unit - Long, 0.0) / 2.0, Y * Unit);
	C.DrawText(Text);
}

function string Either(bool bFirst, string First, string Second)
{
	if (bFirst)
		return First;
	return Second;
}

function string KeyName(int Key)
{
	if (Key >= FIRST_F_KEY && Key < FIRST_F_KEY + 12)
		return "F" $ (Key - FIRST_F_KEY + 1);
	// Letters and digits have the numbers that they have as text.
	if ((Key >= 48 && Key <= 57) || (Key >= 65 && Key <= 90))
		return Chr(Key);
	return "#" $ Key;
}

defaultproperties
{
	Volume=-1.0
	DollCorner="bottomLeft"
	DollSize=25
	Corners(0)="off"
	Corners(1)="topLeft"
	Corners(2)="topRight"
	Corners(3)="bottomLeft"
	Corners(4)="bottomRight"
	MenuKey=118
	WheelKey=66
	MenuFont=Font'P2Fonts.Fancy48'
	CellTexture=Texture'MpHUD.HUD.field_gray'
	FillTexture=Texture'Engine.WhiteSquareTexture'
	OpenSound=Sound'MiscSounds.Menu.MenuNew'
	ClickSound=Sound'MiscSounds.Menu.MenuClick'
	TitleText="Avatars"
	DudeText="The Dude"
	TogglesText="Toggles"
	HeightText="Height"
	OwnText="avatar's"
	GameText="Dude's"
	VolumeText="Voice"
	BystandersText="Bystanders wear avatars"
	ReactionsText="Reactions"
	BackText="Back"
	MoreText="More"
	TurnOnText="Turn on"
	TurnOffText="Turn off"
	PlayText="Play"
	OpenText="Open"
	ClickText="A click keeps the wheel open"
	RightText="Right click: back"
	OnText="on"
	OffText="off"
	MenuKeyText="This menu"
	WheelKeyText="Toggle wheel"
	PressText="press a key"
	DollText="Doll"
	SizeText="Doll size"
	CornerText(0)="off"
	CornerText(1)="top left"
	CornerText(2)="top right"
	CornerText(3)="bottom left"
	CornerText(4)="bottom right"
	NoneText="There are no avatars yet. Run sona-postal2, then come back."
}
