//=============================================================================
// SonaWearer: dresses one character, alive or dead, and watches what happens to it.
//=============================================================================
class SonaWearer extends Info;

// What happens to a character, in the order the converter uses. The last three are states.
const DAMAGED = 0;
const DYING = 1;
const ATTACKING = 2;
const KILLING = 3;
const DEAD = 4;
const LOW_HEALTH = 5;
const BURNING = 6;

// Half of the Dude's height. A character is drawn around its middle, so its size also moves its feet.
const HALF_HEIGHT = 78.0;
const LOW_HEALTH_SHARE = 0.25;

var vector HeadPlace, OldHeadPlace;    // The converter fits heads to this place on the neck.
var P2MoCapPawn Body;
var transient SonaMenu Menu;           // Nothing of an avatar may end up in a saved game, so all of this is transient.
var transient SonaOutfit Outfit;
var transient Mesh OldBody, OldHead;
var transient array<Material> OldBodySkins, OldHeadSkins;
var SonaArms Arms, Leg;
var bool bStranger;                    // Not the player.
var string StrangerId;                 // Keeps the avatar of a stranger the same after saving and loading.
var int LastHealth;
var bool bFiring;
var int WasOn[7];                      // The states, by the numbers above.

static function SonaWearer Of(Pawn Other)
{
	local SonaWearer Wearer;

	foreach Other.ChildActors(class'SonaWearer', Wearer)
		return Wearer;
	return None;
}

static function Give(Pawn Other)
{
	local SonaWearer Wearer;

	if (P2MoCapPawn(Other) == None || Of(Other) != None)
		return;
	Wearer = Other.Spawn(class'SonaWearer', Other);
	Wearer.Body = P2MoCapPawn(Other);
	Wearer.bStranger = P2Player(Other.Controller) == None;
	Wearer.LastHealth = Other.Health;
}

event Tick(float Delta)
{
	if (Body == None || Body.bDeleteMe)
	{
		Destroy();
		return;
	}
	if (Menu == None)
		Menu = class'SonaMenu'.static.Of(P2GameInfo(Level.Game).GetPlayer());
	if (Menu != None && !bStranger)
		Menu.Me = self;
	if (Outfit == None)
		Change();
	if (Outfit == None)
		return;

	// A body on the ground must not change its mesh.
	if (Body.Mesh != Outfit.Avatar.Body && Body.Health > 0)
		PutOn();
	Notice();
	Outfit.Advance(Delta, Body);
	Outfit.Dress(Body, 0);
	if (Body.MyHead != None)
		Outfit.Dress(Body.MyHead, 1);
	if (!bStranger)
	{
		Hold(Arms, P2Weapon(Body.Weapon));
		Hold(Leg, Body.MyFoot);
	}
}

// Changes into the avatar that the menu names, or back into the game's own character.
function Change()
{
	local SonaAvatar Avatar;

	if (Body.Health <= 0)
		return;
	TakeOff();
	if (Menu != None)
		Avatar = Menu.AvatarFor(self);
	if (Avatar == None)
		return;
	Outfit = new(None) class'SonaOutfit';
	Outfit.Wear(Avatar);
	Menu.RestoreToggles(Outfit);
}

function PutOn()
{
	local int i;

	OldBody = Body.Mesh;
	OldBodySkins.Length = 0;
	for (i = 0; i < Body.Skins.Length; i++)
		OldBodySkins[i] = Body.Skins[i];
	Body.SetMyMesh(Outfit.Avatar.Body,, true);
	Resize();
	if (Body.MyHead == None)
		return;
	if (Body.MyHead.Mesh != Outfit.Avatar.Head)
	{
		OldHead = Body.MyHead.Mesh;
		OldHeadPlace = Body.MyHead.RelativeLocation;
		OldHeadSkins.Length = 0;
		for (i = 0; i < Body.MyHead.Skins.Length; i++)
			OldHeadSkins[i] = Body.MyHead.Skins[i];
	}
	ChangeHead(Outfit.Avatar.Head, HeadPlace);
}

function ChangeHead(Mesh NewHead, vector Place)
{
	class'SonaOutfit'.static.PutOn(Body.MyHead, NewHead);
	Body.MyHead.SetRelativeLocation(Place);
	Head(Body.MyHead).SetupAnims();
}

function Resize()
{
	local float Size;

	Size = 1.0;
	if (Outfit != None && Menu.bOwnHeight)
		Size = Outfit.Avatar.OwnScale;
	Body.SetDrawScale(Size * Body.default.DrawScale);
	Body.PrePivot.Z = HALF_HEIGHT * (Size - 1.0);
	Body.SetHeadScale(Size);
}

function TakeOff()
{
	local int i;

	DropArms();
	if (Outfit == None)
		return;
	if (Body.Mesh == Outfit.Avatar.Body && Body.Health > 0)
	{
		Outfit = None;
		Body.SetMyMesh(OldBody,, true);
		for (i = 0; i < OldBodySkins.Length; i++)
			Body.Skins[i] = OldBodySkins[i];
		Resize();
		if (Body.MyHead != None)
		{
			ChangeHead(OldHead, OldHeadPlace);
			for (i = 0; i < OldHeadSkins.Length; i++)
				Body.MyHead.Skins[i] = OldHeadSkins[i];
		}
	}
	Outfit = None;
}

function DropArms()
{
	if (Arms != None)
		Arms.Destroy();
	if (Leg != None)
		Leg.Destroy();
}

function Notice()
{
	local bool bNow;

	if (Body.Health < LastHealth)
	{
		React(DAMAGED, float(LastHealth - Body.Health) / Body.HealthMax);
		if (Body.Health <= 0)
			React(DYING, 1.0);
	}
	LastHealth = Body.Health;
	bNow = P2Weapon(Body.Weapon) != None && P2Weapon(Body.Weapon).IsFiring();
	if (bNow && !bFiring)
		React(ATTACKING, 1.0);
	bFiring = bNow;
	NoticeState(DEAD, Body.Health <= 0);
	NoticeState(LOW_HEALTH, Body.Health > 0 && Body.Health < Body.HealthMax * LOW_HEALTH_SHARE);
	NoticeState(BURNING, Body.MyBodyFire != None);
}

function NoticeState(int State, bool bNow)
{
	if (WasOn[State] == int(bNow))
		return;
	WasOn[State] = int(bNow);
	React(State, float(bNow));
}

function NoticeKill()
{
	React(KILLING, 1.0);
}

function React(int What, float Value)
{
	local Sound Voice;

	if (Outfit != None)
		Voice = Outfit.React(What, Value);
	if (Voice != None)
		Body.PlaySound(Voice, SLOT_Talk, Menu.Volume,, Body.TransientSoundRadius);
}

function Hold(out SonaArms Limb, P2Weapon Weapon)
{
	if (Limb != None && (Weapon == None || Outfit.Avatar.Arms.Length == 0))
		Limb.Destroy();
	if (Weapon == None || Outfit.Avatar.Arms.Length == 0)
		return;
	if (Limb == None || Limb.bDeleteMe)
		Limb = Spawn(class'SonaArms', Body);
	Limb.Hold(Weapon, Outfit);
}

event Destroyed()
{
	DropArms();
	Super.Destroyed();
}

event PreSaveGame()
{
	Super.PreSaveGame();
	TakeOff();
	Menu = None;
}

defaultproperties
{
	HeadPlace=(X=-0.8,Y=-2.0,Z=0.0)
}
