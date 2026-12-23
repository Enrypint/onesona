//=============================================================================
// SonaDoll: a small copy of an avatar, for the menu and for a corner of the screen. Its head and the things in its hands
// are dolls too.
//=============================================================================
class SonaDoll extends Actor;

const FEET = 78.0;                     // From the middle of a character down to the ground,
const NECK = 65.0;                     // and up to where its head begins.
const CHIN = 5.0;                      // How far heads reach below that.
const EYELIDS = 4;                     // Channels of the game's heads.
const MOUTH = 2;

var SonaAvatar Avatar;
var SonaDoll HeadDoll;
var array<SonaDoll> Held;
var float Tall;
var vector Hips;                       // Where the first bone is at rest.
var array<name> Bones;                 // Parents before children.

static function SonaDoll Make(Actor Place, SonaAvatar NewAvatar)
{
	local SonaDoll Doll;

	Doll = Place.Spawn(class'SonaDoll', Place,,, rot(0,0,0));
	Doll.Show(NewAvatar);
	return Doll;
}

function Show(SonaAvatar NewAvatar)
{
	local plane Ball;

	Avatar = NewAvatar;
	class'SonaOutfit'.static.PutOn(self, Avatar.Body);
	HeadDoll = Spawn(class'SonaDoll', self,,, rot(0,0,0));
	HeadDoll.bHidden = false;
	class'SonaOutfit'.static.PutOn(HeadDoll, Avatar.Head);
	HeadDoll.PlayAnim('base');
	// The ball around a head has the same middle as the head, so this finds its top.
	Ball = HeadDoll.GetRenderBoundingSphere();
	Tall = FEET + NECK + CHIN + 2.0 * (Ball.Z - HeadDoll.Location.Z);
	AttachToBone(HeadDoll, 'MALE01 head');
	HeadDoll.SetRelativeLocation(class'SonaWearer'.default.HeadPlace);
	HeadDoll.SetRelativeRotation(rot(0,-16384,16384));
}

// Stands on a spot. With a character to copy it does what that one does, and holds the same things.
function Stand(vector Spot, rotator Facing, float Size, optional P2MoCapPawn Body)
{
	local vector Middle;

	SetDrawScale(Size);
	HeadDoll.SetDrawScale(Size);
	SetRotation(Facing);
	Middle.Z = FEET;
	if (Body != None)
	{
		// Crouching and walking move the hips.
		Middle += (Body.GetBoneCoords(Bones[0]).Origin - Body.Location - Body.PrePivot << Body.Rotation) / Body.DrawScale - Hips;
		CopyPose(Body);
		CopyHeld(Body);
		if (Head(Body.MyHead) != None)
			HeadDoll.CopyFace(Head(Body.MyHead));
	}
	SetLocation(Spot + (Middle * Size >> Facing));
}

// Takes over how every bone is turned, after the game has blended all of its animations.
function CopyPose(Actor Body)
{
	local int i;
	local vector X, Y, Z;

	for (i = 0; i < Bones.Length; i++)
	{
		GetAxes(Body.GetBoneRotation(Bones[i]), X, Y, Z);
		X = X << Body.Rotation >> Rotation;
		Y = Y << Body.Rotation >> Rotation;
		Z = Z << Body.Rotation >> Rotation;
		SetBoneDirection(Bones[i], OrthoRotation(X, Y, Z),, 1.0);
	}
}

function CopyHeld(Actor Body)
{
	local int i, Count;

	for (i = 0; i < Body.Attached.Length; i++)
	{
		if (Body.Attached[i] == None || Body.Attached[i].AttachmentBone == '' || Head(Body.Attached[i]) != None
			|| (Body.Attached[i].DrawType != DT_Mesh && Body.Attached[i].DrawType != DT_StaticMesh))
			continue;
		if (Count == Held.Length)
			Held[Count] = Spawn(class'SonaDoll', self);
		Held[Count].CopyThing(Body.Attached[i], self, DrawScale / Body.DrawScale);
		Count++;
	}
	for (i = Count; i < Held.Length; i++)
		Held[i].bHidden = true;
}

function CopyThing(Actor Thing, SonaDoll Holder, float Size)
{
	bHidden = Thing.bHidden;
	Skins = Thing.Skins;
	SetDrawScale(Thing.DrawScale * Size);
	if (AttachmentBone != Thing.AttachmentBone || Mesh != Thing.Mesh || StaticMesh != Thing.StaticMesh)
	{
		SetDrawType(Thing.DrawType);
		SetStaticMesh(Thing.StaticMesh);
		LinkMesh(Thing.Mesh);
		Holder.AttachToBone(self, Thing.AttachmentBone);
	}
	SetRelativeLocation(Thing.RelativeLocation);
	SetRelativeRotation(Thing.RelativeRotation);
}

// Blinks and talks along. Moods come from the reactions of the avatar.
function CopyFace(Head Face)
{
	CopyChannel(Face, EYELIDS, !Face.bKillTalk);
	CopyChannel(Face, MOUTH, Face.bKillTalk || Face.bChanting);
}

function CopyChannel(Actor Face, int Channel, bool bOn)
{
	local name Sequence;
	local float Frame, Rate;

	Face.GetAnimParams(Channel, Sequence, Frame, Rate);
	AnimBlendParams(Channel, float(bOn && Frame >= 0.0));
	if (Sequence != '')
		PlayAnimAt(Sequence, 1.0, 0.0, Channel, FMax(Frame, 0.0));
}

event Destroyed()
{
	local int i;

	if (HeadDoll != None)
		HeadDoll.Destroy();
	for (i = 0; i < Held.Length; i++)
		Held[i].Destroy();
	Super.Destroyed();
}

defaultproperties
{
	DrawType=DT_Mesh
	RemoteRole=ROLE_None
	bHidden=true
	bUnlit=true
	bCollideActors=false
	bCollideWorld=false
	bBlockActors=false
	bBlockPlayers=false
	Hips=(X=0.5,Z=8.8)
	Bones(0)="MALE01 pelvis"
	Bones(1)="MALE01 spine"
	Bones(2)="MALE01 spine1"
	Bones(3)="MALE01 spine2"
	Bones(4)="MALE01 neck"
	Bones(5)="MALE01 head"
	Bones(6)="MALE01 l clavicle"
	Bones(7)="MALE01 l upperarm"
	Bones(8)="MALE01 l forearm"
	Bones(9)="MALE01 l hand"
	Bones(10)="MALE01 r clavicle"
	Bones(11)="MALE01 r upperarm"
	Bones(12)="MALE01 r forearm"
	Bones(13)="MALE01 r hand"
	Bones(14)="MALE01 l thigh"
	Bones(15)="MALE01 l calf"
	Bones(16)="MALE01 l foot"
	Bones(17)="MALE01 r thigh"
	Bones(18)="MALE01 r calf"
	Bones(19)="MALE01 r foot"
}
