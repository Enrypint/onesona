//=============================================================================
// SonaOutfit: how one avatar looks right now, and the actors that show it.
//=============================================================================
class SonaOutfit extends Object;

const FIRST_STATE = 4;                 // What SonaWearer reports from here on lasts until it is over.
const BIG_HIT = 0.25;
const FOREVER = 1000000.0;
const EASE = 16.0;                     // How fast shapes change, per second.
const MAX_SWAY = 7000.0;

var SonaAvatar Avatar;
var array<int> ToggleOn;
var array<float> ReactionLeft;         // Seconds that each reaction still lasts.
var array<Material> Skins;             // The material of every part.
var array<float> Shape, ShapeWanted;
var float Sway, SwaySpeed, Lift;       // Ears and tails lag behind turns and steps.
var int LastYaw;

function Wear(SonaAvatar NewAvatar)
{
	local int i;

	Avatar = NewAvatar;
	for (i = 0; i < Avatar.ToggleOn.Length; i++)
		ToggleOn[i] = Avatar.ToggleOn[i];
	ReactionLeft.Length = Avatar.ReactionOn.Length;
	Shape.Length = Avatar.Shapes;
	Rebuild();
}

function SetToggle(int Toggle, bool bOn)
{
	ToggleOn[Toggle] = int(bOn);
	Rebuild();
}

function bool IsActive(int Look)
{
	if (Look < ToggleOn.Length)
		return ToggleOn[Look] != 0;
	return ReactionLeft[Look - ToggleOn.Length] > 0.0;
}

// Applies the active looks in order, so the last one wins.
function Rebuild()
{
	local array<int> Visible, Drawn;
	local int i, Target;

	for (i = 0; i < Avatar.PartOptional.Length; i++)
		Visible[i] = 1 - Avatar.PartOptional[i];
	for (i = 0; i < Avatar.Materials.Length; i++)
		Drawn[i] = i;
	for (i = 0; i < Avatar.Shapes; i++)
		ShapeWanted[i] = 0.0;

	for (i = 0; i < Avatar.EditLook.Length; i++)
	{
		if (!IsActive(Avatar.EditLook[i]))
			continue;
		Target = Avatar.EditTarget[i];
		switch (Avatar.EditKind[i])
		{
			case 0: Visible[Target] = 1; break;
			case 1: Visible[Target] = 0; break;
			case 2: Drawn[Target] = int(Avatar.EditValue[i]); break;
			case 3: ShapeWanted[Target] = Avatar.EditValue[i]; break;
		}
	}
	for (i = 0; i < Visible.Length; i++)
	{
		if (Visible[i] != 0)
			Skins[i] = Avatar.Materials[Drawn[Avatar.PartMaterial[i]]];
		else
			Skins[i] = Avatar.Nothing;
	}
}

// Value is the strength of an event, or 1 and 0 for the start and the end of a state. Returns the sound to play.
function Sound React(int What, float Value)
{
	local int i, Tier;
	local Sound Voice;

	Tier = 1;
	if (Value >= BIG_HIT)
		Tier = 2;
	for (i = 0; i < Avatar.ReactionOn.Length; i++)
	{
		if (Avatar.ReactionOn[i] != What || (Avatar.ReactionTier[i] != 0 && Avatar.ReactionTier[i] != Tier))
			continue;
		if (What < FIRST_STATE)
			ReactionLeft[i] = Avatar.ReactionSeconds[i];
		else
			ReactionLeft[i] = FOREVER * Value;
		if (Value > 0.0)
			Voice = FindSound(i + ToggleOn.Length, Voice);
	}
	Rebuild();
	return Voice;
}

function bool Lasts(int Reaction)
{
	return Avatar.ReactionOn[Reaction] >= FIRST_STATE;
}

// Plays one reaction for the player, or starts and ends it if it lasts. Returns the sound to play.
function Sound Play(int Reaction)
{
	local bool bEnds;

	bEnds = Lasts(Reaction) && ReactionLeft[Reaction] > 0.0;
	if (bEnds)
		ReactionLeft[Reaction] = 0.0;
	else if (Lasts(Reaction))
		ReactionLeft[Reaction] = FOREVER;
	else
		ReactionLeft[Reaction] = Avatar.ReactionSeconds[Reaction];
	Rebuild();
	if (bEnds)
		return None;
	return FindSound(Reaction + ToggleOn.Length, None);
}

// One of the look's sounds at random, or Other if it has none.
function Sound FindSound(int Look, Sound Other)
{
	local int i, Count;

	for (i = 0; i < Avatar.SoundLook.Length; i++)
	{
		if (Avatar.SoundLook[i] != Look)
			continue;
		Count++;
		if (Rand(Count) == 0)
			Other = Avatar.Sounds[i];
	}
	return Other;
}

function Advance(float Delta, Actor Body)
{
	local int i;
	local bool bEnded;

	for (i = 0; i < ReactionLeft.Length; i++)
	{
		if (ReactionLeft[i] <= 0.0 || ReactionLeft[i] == FOREVER)
			continue;
		ReactionLeft[i] -= Delta;
		bEnded = bEnded || ReactionLeft[i] <= 0.0;
	}
	if (bEnded)
		Rebuild();
	for (i = 0; i < Shape.Length; i++)
		Shape[i] += (ShapeWanted[i] - Shape[i]) * FMin(1.0, Delta * EASE);

	SwaySpeed -= (Sway * 70.0 + SwaySpeed * 7.0) * Delta;
	Sway += SwaySpeed * Delta - (((Body.Rotation.Yaw - LastYaw) << 16) >> 16) * 0.6;
	Sway = FClamp(Sway, -MAX_SWAY, MAX_SWAY);
	LastYaw = Body.Rotation.Yaw;
	Lift += (FMin(VSize(Body.Velocity) * 8.0, MAX_SWAY) - Lift) * FMin(1.0, Delta * 5.0);
}

// Puts the look on an actor that has mesh number MeshNumber of the avatar.
function Dress(Actor Doll, int MeshNumber)
{
	local int i;
	local vector Slide;
	local rotator Turn;

	for (i = 0; i < Skins.Length; i++)
		if (i >= Doll.Skins.Length || Doll.Skins[i] != Skins[i])
			Doll.Skins[i] = Skins[i];

	for (i = 0; i < Avatar.ShapeOf.Length; i++)
	{
		if (Avatar.ShapeMesh[i] != MeshNumber)
			continue;
		Slide.X = Avatar.SlideX[i];
		Slide.Y = Avatar.SlideY[i];
		Slide.Z = Avatar.SlideZ[i];
		Doll.SetBoneLocation(Avatar.ShapeBone[i], Slide, Shape[Avatar.ShapeOf[i]]);
	}
	for (i = 0; i < Avatar.SpringBone.Length; i++)
	{
		if (Avatar.SpringMesh[i] != MeshNumber)
			continue;
		Turn.Yaw = (Sway + 500.0 * Sin(Doll.Level.TimeSeconds * 2.5)) * Avatar.SpringShare[i];
		Turn.Pitch = Lift * Avatar.SpringShare[i];
		Doll.SetBoneRotation(Avatar.SpringBone[i], Turn, 0, 1.0);
	}
}

static function PutOn(Actor Doll, Mesh NewMesh)
{
	Doll.LinkMesh(NewMesh);
	Doll.LinkSkelAnim(Doll.GetDefaultAnim(SkeletalMesh(NewMesh)));
}

defaultproperties
{
}
