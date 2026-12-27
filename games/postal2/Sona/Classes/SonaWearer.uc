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
var transient bool bWasHit;            // Since the last tick, by anything that the game counts as damage.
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
	local int State;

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
	// What lasts already, for example after loading, shows without its sound.
	for (State = DEAD; State < ArrayCount(WasOn); State++)
	{
		WasOn[State] = int(IsOn(State));
		if (WasOn[State] != 0)
			Outfit.React(State, 1.0);
	}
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

// The game complains about every look at an actor that is gone, so nothing may keep one.
function DropArms()
{
	if (Arms != None)
		Arms.Destroy();
	if (Leg != None)
		Leg.Destroy();
	Arms = None;
	Leg = None;
	if (Menu != None && !bStranger)
		Menu.DropCornerDoll();
}

function Notice()
{
	local int State;
	local bool bNow;

	// Health also falls without a hit: when the game restores it after loading, or when a script of the map sets it.
	if (bWasHit && Body.Health < LastHealth)
		React(DAMAGED, float(LastHealth - Body.Health) / Body.HealthMax);
	if (LastHealth > 0 && Body.Health <= 0)
		React(DYING, 1.0);
	bWasHit = false;
	LastHealth = Body.Health;
	bNow = P2Weapon(Body.Weapon) != None && P2Weapon(Body.Weapon).IsFiring();
	if (bNow && !bFiring)
		React(ATTACKING, 1.0);
	bFiring = bNow;
	for (State = DEAD; State < ArrayCount(WasOn); State++)
	{
		if (WasOn[State] == int(IsOn(State)))
			continue;
		WasOn[State] = 1 - WasOn[State];
		React(State, WasOn[State]);
	}
}

function bool IsOn(int State)
{
	switch (State)
	{
		case DEAD: return Body.Health <= 0;
		case LOW_HEALTH: return Body.Health > 0 && Body.Health < Body.HealthMax * LOW_HEALTH_SHARE;
		case BURNING: return Body.MyBodyFire != None;
	}
	return false;
}

function NoticeKill()
{
	React(KILLING, 1.0);
}

function Say(Sound Voice)
{
	if (Voice != None)
		Body.PlaySound(Voice, SLOT_Talk, Menu.Volume,, Body.TransientSoundRadius);
}

function React(int What, float Value)
{
	local Sound Voice;

	if (Outfit != None)
		Voice = Outfit.React(What, Value);
	Say(Voice);
}

function Hold(out SonaArms Limb, P2Weapon Weapon)
{
	if (Weapon == None || Outfit.Avatar.Arms.Length == 0)
	{
		if (Limb != None)
			Limb.Destroy();
		Limb = None;
		return;
	}
	if (Limb == None)
		Limb = Spawn(class'SonaArms', Body);
	Limb.Hold(Weapon, Outfit);
}

event Destroyed()
{
	DropArms();
	if (Menu != None && Menu.Me == self)
		Menu.Me = None;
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
