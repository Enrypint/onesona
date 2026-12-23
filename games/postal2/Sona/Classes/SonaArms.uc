//=============================================================================
// SonaArms: the avatar's arms, or its kicking leg, on a weapon in the first person view.
//=============================================================================
class SonaArms extends Actor;

const TWEEN = 0.05;                    // Weapons blend between their animations for this long.

var transient P2Weapon Gun;
var transient Mesh GunMesh;            // Weapons change their mesh, for example with a cat on the barrel.
var transient int Number;
var transient name Playing;
var transient array<Material> Hands;    // What the weapon had on its hands before they were hidden.

function Hold(P2Weapon NewGun, SonaOutfit Outfit)
{
	local P2DualWieldWeapon Pair;

	if (Gun != NewGun || GunMesh != NewGun.Mesh || Mesh != Outfit.Avatar.Arms[Number])
	{
		if (Gun != NewGun)
			ShowHands();
		Grip(NewGun, Outfit.Avatar);
	}
	HideHands(Outfit.Avatar.Nothing);
	AmbientGlow = Gun.AmbientGlow;
	Outfit.Dress(self, 2 + Number);

	// With a weapon in each hand, the game folds away the left arm of the right one.
	Pair = P2DualWieldWeapon(Gun);
	if (Pair != None)
		SetBoneScale(0, float(!Pair.bDualWielding), Pair.LeftHandBoneName);
}

function Grip(P2Weapon NewGun, SonaAvatar Avatar)
{
	Gun = NewGun;
	GunMesh = Gun.Mesh;
	Number = Avatar.FindArms(GunMesh);
	LinkMesh(Avatar.Arms[Number]);
	LinkSkelAnim(GetDefaultAnim(SkeletalMesh(GunMesh)));
	Gun.AttachToBone(self, Avatar.ArmsBone[Number]);
	SetRelativeLocation(vect(0,0,0));
	SetRelativeRotation(rot(0,0,0));
	Playing = '';
}

// Copies the weapon's animation. Called right before the picture is drawn, when the weapon has already moved.
function Follow()
{
	local name Sequence;
	local float Frame, Rate;

	if (Gun == None)
		return;
	Gun.GetAnimParams(0, Sequence, Frame, Rate);
	if (Sequence != Playing)
	{
		PlayAnim(Sequence, 1.0, TWEEN);
		Playing = Sequence;
	}
	// The frame is negative while the weapon still blends.
	if (Frame >= 0.0)
		FreezeAnimAt(Frame);
}

// The game has no list of the skins that are hands, but their textures have telling names.
function bool IsHand(int Skin)
{
	local string Path;

	Path = Caps(string(Gun.default.Skins[Skin]));
	return Gun.IsA('FootWeapon') || InStr(Path, "HANDS") >= 0 || InStr(Path, "ARMS") >= 0;
}

// The game puts new hands on its weapons when the Dude changes his clothes, so this runs all the time.
function HideHands(Material Nothing)
{
	local int i;

	for (i = 0; i < Gun.default.Skins.Length; i++)
	{
		if (Gun.Skins[i] == Nothing || !IsHand(i))
			continue;
		Hands[i] = Gun.Skins[i];
		Gun.Skins[i] = Nothing;
	}
}

function ShowHands()
{
	local int i;

	for (i = 0; i < Hands.Length; i++)
		if (Hands[i] != None && Gun != None && !Gun.bDeleteMe)
			Gun.Skins[i] = Hands[i];
	Hands.Length = 0;
}

event Destroyed()
{
	ShowHands();
	Super.Destroyed();
}

defaultproperties
{
	DrawType=DT_Mesh
	RemoteRole=ROLE_None
	bOnlyOwnerSee=true
	bCollideActors=false
	bCollideWorld=false
	bBlockActors=false
	bBlockPlayers=false
	bBlockKarma=false
	bBlockZeroExtentTraces=false
	bBlockNonZeroExtentTraces=false
	bProjTarget=false
}
