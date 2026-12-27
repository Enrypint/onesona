// The viewport: draws the engine's vertices with three.js and handles the camera, dragging and the gizmo.
import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { TransformControls } from 'three/addons/controls/TransformControls.js';
import { LineMaterial } from 'three/addons/lines/LineMaterial.js';
import { LineSegments2 } from 'three/addons/lines/LineSegments2.js';
import { LineSegmentsGeometry } from 'three/addons/lines/LineSegmentsGeometry.js';
import type { Avatar } from './avatar';
import { boneIndex, type Chain, type Material, type Prop, type Shape, type Vector } from './engine';
import { pose, STANCES } from './poses';
import type { Gizmo, Highlight, Picking, Studio, View } from './studio.svelte';

/** Flags of the engine's draws, see `view` in crates/sona/src/instance.rs. */
const VIEW_FLAGS: Record<View, number> = { full: 1, eyes: 2, arms: 4 };
const VERTEX_FLOATS = 8;
const GRID_CELL = 0.5;
const DEGREES = 180 / Math.PI;
/** How far from a joint a click still means it, and how far the pointer moves in one, in pixels. */
const REACH = 14;
const STILL = 4;

type Placement = Pick<Prop, 'position' | 'rotation' | 'scale'>;
/** A place that moves with a bone. */
type Point = [bone: number, at?: Vector];

/** What the stage shows of the skeleton and its physics. */
export interface Shown {
  /** Bones with a joint that the author can point at. */
  bones: number[];
  chains: Chain[];
  /** The chain that is being changed or pointed at, and shapes that can be hit. */
  chain?: Chain;
  shapes: Shape[];
}

export class Stage {
  /** Called while the author moves the selected prop. */
  onplace?: (place: Placement) => void;

  #studio: Studio;
  #avatar: Avatar;
  #canvas: HTMLCanvasElement;
  #renderer: THREE.WebGLRenderer;
  #scene = new THREE.Scene();
  #camera = new THREE.PerspectiveCamera(30, 1, 0.02, 100);
  #orbit: OrbitControls;
  #grid = new THREE.GridHelper(40, 40 / GRID_CELL);
  #sun = new THREE.DirectionalLight('white', 1.9);
  /** Everything that moves with the character. */
  #body = new THREE.Group();
  #geometry = new THREE.BufferGeometry();
  #mesh = new THREE.Mesh<THREE.BufferGeometry, THREE.Material[]>(this.#geometry, []);
  #stream = new THREE.InterleavedBuffer(new Float32Array(), VERTEX_FLOATS);
  /** Marks what the author points at: once on the surface, once faintly through everything. */
  #markMaterials = [markMaterial(false), markMaterial(true)];
  #markMeshes = this.#markMaterials.map((material) => new THREE.Mesh(new THREE.BufferGeometry(), material));
  /** The joints that the author chooses a bone from, the lines between them, and the joint that is chosen or pointed at. */
  #joints = overlay(2, new THREE.Points(new THREE.BufferGeometry(), jointMaterial(9)));
  #links = overlay(1, new THREE.LineSegments(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ color: '#8a8a8a' })));
  #joint = overlay(3, new THREE.Points(new THREE.BufferGeometry(), jointMaterial(15)));
  /** Every chain that swings, the chosen one, and how far its bones may turn. */
  #chains = overlay(1, new LineSegments2(new LineSegmentsGeometry(), new LineMaterial({ linewidth: 2 })));
  #chain = overlay(2, new LineSegments2(new LineSegmentsGeometry(), new LineMaterial({ linewidth: 4 })));
  #reach = overlay(1, new THREE.LineSegments(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ opacity: 0.6 })));
  /** The thickness of the chosen chain and what it can hit. */
  #bulk = overlay(1, new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshBasicMaterial({ opacity: 0.2, depthWrite: false })));
  #shape = overlay(1, new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshBasicMaterial({ color: '#8a8a8a', opacity: 0.4, depthWrite: false, side: THREE.DoubleSide })));
  #bodies = new THREE.Group();
  #shown?: Shown;
  /** Whether the pointer marks a bone, not a list. */
  #points = false;
  #picking?: Picking;
  #press?: { x: number; y: number };
  #view: View = 'full';
  #gizmo: TransformControls;
  /** Follows the bone that carries the selected prop. */
  #socket = new THREE.Group();
  #handle = new THREE.Object3D();
  #prop?: Prop;
  /** Scale of the prop when the author took hold of the gizmo. */
  #firstScale = 1;
  #carrier = -1;

  #version = -1;
  /** By the picture and how its colours are read. */
  #textures = new Map<string, THREE.Texture>();
  #opened = -1;
  #look = '';
  #height = 1.6;
  #time = 0;
  #last = 0;
  #travel = 0;
  /** How far the author has dragged the character away. */
  #pull = new THREE.Vector3();
  #grab?: { plane: THREE.Plane; from: THREE.Vector3 };
  #gaze?: { yaw: number; pitch: number };
  #resizes: ResizeObserver;

  constructor(canvas: HTMLCanvasElement, studio: Studio) {
    this.#canvas = canvas;
    this.#studio = studio;
    this.#avatar = studio.avatar;
    this.#renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    this.#renderer.shadowMap.enabled = true;
    this.#renderer.shadowMap.type = THREE.VSMShadowMap;
    this.#listen();

    this.#orbit = new OrbitControls(this.#camera, canvas);
    this.#orbit.maxDistance = 40;
    this.#orbit.autoRotateSpeed = 1;
    this.#orbit.addEventListener('start', () => (this.#orbit.autoRotate = false));
    this.#gizmo = new TransformControls(this.#camera, canvas);
    this.#gizmo.setSpace('local');
    this.#gizmo.setSize(0.7);
    this.#gizmo.setColors('#e0484d', '#4ea65a', '#4c86e0', '#ffffff');
    this.#gizmo.addEventListener('dragging-changed', ({ value }) => {
      this.#orbit.enabled = !value;
      if (value) this.#firstScale = this.#handle.scale.x;
      else this.carry(this.#prop);
    });
    this.#gizmo.addEventListener('objectChange', () => this.#place());

    const floor = new THREE.Mesh(new THREE.CircleGeometry(20, 48).rotateX(-Math.PI / 2), new THREE.ShadowMaterial({ opacity: 0.22 }));
    floor.receiveShadow = true;
    this.#sun.castShadow = true;
    this.#sun.position.set(1.6, 4, 3);
    Object.assign(this.#sun.shadow, { radius: 7, blurSamples: 16, bias: -0.0004, normalBias: 0.01 });
    this.#sun.shadow.mapSize.set(1024, 1024);
    const fill = new THREE.HemisphereLight('white', '#8c8c8c', 1.35);
    this.#mesh.castShadow = true;
    this.#socket.matrixAutoUpdate = false;
    this.#socket.add(this.#handle);
    this.#body.add(this.#mesh, ...this.#markMeshes, this.#links, this.#joints, this.#joint, this.#chains, this.#chain, this.#reach, this.#bodies, this.#socket);
    this.show();
    for (const mesh of [this.#mesh, ...this.#markMeshes]) mesh.frustumCulled = false;
    this.#scene.add(this.#grid, floor, this.#sun, this.#sun.target, fill, this.#body, this.#gizmo.getHelper());

    this.#resizes = new ResizeObserver(() => this.#resize());
    this.#resizes.observe(canvas.parentElement!);
    this.frame();
    this.#renderer.setAnimationLoop((now) => this.#draw(now));
  }

  dispose() {
    this.#renderer.setAnimationLoop(null);
    this.#resizes.disconnect();
    this.#gizmo.dispose();
    this.#textures.forEach((texture) => texture.dispose());
    this.#orbit.dispose();
    this.#renderer.dispose();
  }

  /** Takes the colours of the current theme from the canvas element's style. */
  paint() {
    const { backgroundColor, color, accentColor } = getComputedStyle(this.#canvas);
    this.#scene.background = new THREE.Color(backgroundColor);
    this.#scene.fog = new THREE.Fog(backgroundColor);
    const line = this.#grid.material as THREE.LineBasicMaterial;
    line.vertexColors = false;
    line.color = new THREE.Color(color);
    const accented = [this.#joint, this.#chains, this.#chain, this.#reach, this.#bulk].map(({ material }) => material as THREE.MeshBasicMaterial);
    [...this.#markMaterials, ...accented].forEach((material) => material.color.set(accentColor));
  }

  /** Puts the camera where the whole avatar is in sight. */
  frame() {
    this.#orbit.target.set(0, this.#height * 0.52, 0);
    const distance = (this.#height * 0.66) / Math.tan(this.#camera.fov / 2 / DEGREES);
    this.#camera.position.set(0.32, 0.12, 1).normalize().multiplyScalar(distance).add(this.#orbit.target);
    this.#orbit.update();
  }

  /** Walks slowly around the avatar until somebody takes the camera. */
  setTurning(turns: boolean) {
    this.#orbit.autoRotate = turns && !matchMedia('(prefers-reduced-motion: reduce)').matches;
  }

  setView(view: View) {
    const inside = view !== 'full';
    this.#view = view;
    this.#look = '';
    this.#orbit.enabled = !inside;
    this.#camera.fov = inside ? 70 : 30;
    this.#camera.updateProjectionMatrix();
    this.#gaze = inside ? { yaw: 0, pitch: view === 'eyes' ? -1.05 : -0.5 } : undefined;
    if (!inside) this.frame();
  }

  /** Attaches the gizmo to a prop, or removes it. */
  carry(prop?: Prop) {
    const model = this.#avatar.model;
    this.#prop = prop;
    this.#carrier = prop && model ? boneIndex(model, prop.bone) : -1;
    if (!prop || this.#carrier < 0) return void this.#gizmo.detach();
    if (!this.#gizmo.dragging) {
      this.#handle.position.fromArray(prop.position);
      this.#handle.rotation.set(...(prop.rotation.map((angle) => angle / DEGREES) as Vector), 'XYZ');
      this.#handle.scale.setScalar(prop.scale);
    }
    this.#gizmo.attach(this.#handle);
  }

  setGizmo(mode: Gizmo) {
    this.#gizmo.setMode(mode);
  }

  /** Asks for a bone. The author answers by clicking on its joint. */
  setPicking(picking?: Picking) {
    this.#picking = picking;
  }

  /** Shows joints of the skeleton and what swings, over everything else. */
  show(shown?: Shown) {
    this.#shown = shown;
    const { bones = [], chains = [], chain, shapes = [] } = shown ?? {};
    const parents = this.#avatar.model?.bones ?? [];
    const listed = new Set(bones);
    follow(this.#joints, bones.map((bone) => [bone]));
    follow(this.#links, bones.flatMap((bone): Point[] => (listed.has(parents[bone]!.parent ?? -1) ? [[parents[bone]!.parent!], [bone]] : [])));
    follow(this.#joint, bones.length ? [[0]] : []);

    const segments = (chain: Chain) => chain.joints.filter(({ tail }) => tail.some((axis) => axis !== 0));
    const lines = (chain: Chain) => segments(chain).flatMap(({ bone, tail }): Point[] => [[bone], [bone, tail]]);
    follow(this.#chains, chains.flatMap(lines));
    follow(this.#chain, chain ? lines(chain) : []);
    const ring = (holder: number, reach: Vector[]) => reach.flatMap((point, i): Point[] => [[holder, point], [holder, reach[(i + 1) % reach.length]!]]);
    follow(this.#reach, chain?.joints.flatMap(({ holder, reach }) => (holder !== null && reach ? ring(holder, reach) : [])) ?? []);

    for (const { geometry } of this.#bodies.children as THREE.Mesh[]) geometry.dispose();
    this.#bodies.clear();
    const add = (bone: number, geometry: THREE.BufferGeometry, like: THREE.Mesh) => {
      const mesh = new THREE.Mesh(geometry, like.material);
      Object.assign(mesh, { matrixAutoUpdate: false, frustumCulled: false, renderOrder: 1 });
      mesh.userData.bone = bone;
      this.#bodies.add(mesh);
    };
    if (chain) for (const { bone, tail, radius } of segments(chain)) if (radius > 0) add(bone, capsule([0, 0, 0], tail, radius), this.#bulk);
    for (const { bone, from, to, radius, kind } of shapes) add(bone, kind === 'plane' ? plane(from, to) : capsule(from, to, radius), this.#shape);
  }

  setHighlight(highlight?: Highlight) {
    const triangles = highlight && highlight.kind !== 'collider' ? this.#avatar.preview?.triangles(highlight.kind, highlight.name) : undefined;
    for (const mark of this.#markMeshes) {
      mark.visible = !!triangles?.length;
      mark.geometry.setIndex(new THREE.BufferAttribute(triangles ?? new Uint32Array(), 1));
    }
    // A shape is shown by what it does, so its mark stays faint.
    this.#markMaterials[0]!.opacity = highlight?.kind === 'shape' ? 0.2 : 0.72;
    this.#markMaterials[1]!.opacity = highlight?.kind === 'shape' ? 0 : 0.16;
  }

  #draw(now: number) {
    const dt = Math.min((now - this.#last) / 1000, 0.1);
    this.#last = now;
    const preview = this.#avatar.preview;
    if (preview) {
      const { tuning, highlight } = this.#studio;
      const view = this.#view;
      const name = this.#picking ? 't-pose' : this.#studio.pose;
      this.#time += dt;
      const { speed, airborne } = (!this.#avatar.rest && STANCES[name]) || { speed: 0, airborne: false };
      this.#travel += speed * dt;
      preview.setStance(speed, airborne);
      // On a hero, the hero decides about the size.
      preview.tune(this.#avatar.rest ? 1 : tuning.size, tuning.head, tuning.swing);
      if (!this.#grab) this.#pull.multiplyScalar(Math.exp(-dt * 9));
      const root = new THREE.Matrix4().makeTranslation(this.#pull.x, this.#pull.y, this.#pull.z + this.#travel);
      // The avatar walks on the spot here, and the engine wants to know where it is looked at from while it gets on.
      const camera = new THREE.Matrix4().makeTranslation(0, 0, this.#travel).multiply(this.#camera.matrixWorld).multiply(TURNED);
      preview.lookFrom(new Float32Array(camera.elements));
      preview.update(this.#avatar.rest ?? pose(name, this.#time, view === 'arms'), new Float32Array(root.elements), dt);
      this.#body.position.copy(this.#pull);
      this.#grid.position.z = -(this.#travel % GRID_CELL);

      if (this.#version !== this.#avatar.version) this.#upload();
      this.#stream.array.set(preview.vertices());
      this.#stream.needsUpdate = true;
      const look = `${this.#version}/${preview.look()}/${view}`;
      if (this.#look !== look) this.#group(look);
      const bones = preview.bones();
      if (this.#carrier >= 0) this.#socket.matrix.fromArray(bones, this.#carrier * 16);
      if (this.#gaze) this.#lookOut(bones, this.#gaze);
      const { bones: listed = [] } = this.#shown ?? {};
      const marked = highlight?.kind === 'bone' ? highlight.name : this.#picking?.value;
      const bone = marked === undefined ? undefined : listed.find((bone) => this.#nameOf(bone) === marked);
      this.#joint.visible = bone !== undefined;
      if (bone !== undefined) (this.#joint.userData.points as Point[])[0] = [bone];
      for (const shown of [this.#joints, this.#links, this.#joint, this.#chains, this.#chain, this.#reach]) place(shown, bones);
      for (const body of this.#bodies.children) body.matrix.fromArray(bones, body.userData.bone * 16);
    }
    if (this.#orbit.autoRotate && this.#orbit.enabled) this.#orbit.update(dt);
    const fog = this.#scene.fog as THREE.Fog | null;
    const distance = this.#camera.position.distanceTo(this.#orbit.target);
    if (fog) [fog.near, fog.far] = [distance, distance * 1.5 + 6];
    this.#renderer.render(this.#scene, this.#camera);
  }

  /** Copies everything that stays the same from frame to frame. */
  #upload() {
    const { preview, model, version } = this.#avatar;
    if (!preview || !model) return;
    this.#version = version;
    const vertices = preview.vertices().slice();
    this.#stream = new THREE.InterleavedBuffer(vertices, VERTEX_FLOATS).setUsage(THREE.DynamicDrawUsage);
    for (const { geometry } of [this.#mesh, ...this.#markMeshes]) {
      geometry.dispose();
      geometry.setAttribute('position', new THREE.InterleavedBufferAttribute(this.#stream, 3, 0));
      geometry.setAttribute('normal', new THREE.InterleavedBufferAttribute(this.#stream, 3, 3));
      geometry.setAttribute('uv', new THREE.InterleavedBufferAttribute(this.#stream, 2, 6));
    }
    this.#geometry.setIndex(new THREE.BufferAttribute(preview.indices().slice(), 1));
    this.#geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), Infinity);

    for (const material of this.#mesh.material) material.dispose();
    // Pictures that did not change stay on the graphics card. That makes it possible to pull at a colour.
    const old = this.#textures;
    this.#textures = new Map();
    const texture = (index: number | null, space: THREE.ColorSpace) => {
      if (index === null) return null;
      const [width, height, id] = model.images[index]!;
      const key = `${id}${space}`;
      const known = this.#textures.get(key) ?? old.get(key) ?? imageTexture(preview.image(index).slice(), width, height, space);
      this.#textures.set(key, known);
      return known;
    };
    this.#mesh.material = model.materials.map((material) => surface(material, texture));
    for (const [key, unused] of old) if (!this.#textures.has(key)) unused.dispose();

    let height = 0;
    for (let i = 1; i < vertices.length; i += VERTEX_FLOATS) height = Math.max(height, vertices[i]!);
    this.#height = Math.max(height, 0.2);
    const { camera } = this.#sun.shadow;
    camera.left = camera.bottom = -this.#height;
    camera.right = camera.top = this.#height;
    this.#sun.target.position.y = this.#height / 2;
    camera.updateProjectionMatrix();
    if (this.#opened !== this.#studio.opened && !this.#gaze) this.frame();
    this.#opened = this.#studio.opened;
  }

  #group(look: string) {
    this.#look = look;
    this.#geometry.clearGroups();
    const draws = this.#avatar.preview!.draws();
    for (let i = 0; i < draws.length; i += 4) {
      const [first, count, material, views] = draws.subarray(i, i + 4) as unknown as [number, number, number, number];
      if (views & VIEW_FLAGS[this.#view]) this.#geometry.addGroup(first, count, material);
    }
  }

  /** Puts the camera between the eyes of the avatar. */
  #lookOut(bones: Float32Array, { yaw, pitch }: { yaw: number; pitch: number }) {
    const model = this.#avatar.model!;
    const eyes = ['leftEye', 'rightEye'].map((eye) => boneIndex(model, eye)).filter((bone) => bone >= 0);
    const places = eyes.length ? eyes : [boneIndex(model, 'head')];
    const { position } = this.#camera;
    position.set(0, 0, 0);
    for (const bone of places) {
      const offset = eyes.length ? [0, 0, 0.02] : [0, 0.055 * this.#height, 0.05 * this.#height];
      const at = bone < 0 ? [0, this.#height * 0.9, 0] : bones.subarray(bone * 16 + 12, bone * 16 + 15);
      position.add(new THREE.Vector3(at[0]! + offset[0]!, at[1]! + offset[1]!, at[2]! + offset[2]!));
    }
    position.divideScalar(places.length).add(this.#pull);
    this.#camera.rotation.set(pitch, yaw + Math.PI, 0, 'YXZ');
  }

  #place() {
    const { position, rotation, scale } = this.#handle;
    // Props scale evenly, so whichever axis was pulled decides.
    const change = (value: number) => Math.abs(value - this.#firstScale);
    const even = Math.max(0.001, scale.toArray().reduce((a, b) => (change(b) > change(a) ? b : a)));
    this.onplace?.({
      position: position.toArray().map((value) => round(value, 4)) as Vector,
      rotation: [rotation.x, rotation.y, rotation.z].map((angle) => round(angle * DEGREES, 1)) as Vector,
      scale: round(even, 3),
    });
  }

  /** Dragging the character pulls it around; dragging anything else moves the camera. */
  #listen() {
    const canvas = this.#canvas;
    canvas.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return;
      if (this.#gaze) return canvas.setPointerCapture(event.pointerId);
      this.#press = event;
      if (this.#picking) return;
      const hit = this.#gizmo.axis ? undefined : this.#hit(event);
      if (!hit) return;
      canvas.setPointerCapture(event.pointerId);
      const facing = this.#camera.getWorldDirection(new THREE.Vector3());
      this.#grab = { plane: new THREE.Plane().setFromNormalAndCoplanarPoint(facing, hit), from: hit.sub(this.#pull) };
      this.#orbit.enabled = false;
      canvas.style.cursor = 'grabbing';
    });
    canvas.addEventListener('pointermove', (event) => {
      if (!event.buttons && this.#shown?.bones.length) {
        const bone = this.#jointAt(event);
        const name = bone === undefined ? undefined : this.#nameOf(bone);
        // What a list marks stays until the pointer finds something.
        if (name !== undefined || this.#points) this.#studio.point(name === undefined ? undefined : 'bone', name);
        this.#points = name !== undefined;
        canvas.style.cursor = this.#points ? 'pointer' : '';
        if (this.#picking || this.#points) return;
      }
      if (this.#picking) return;
      if (this.#gaze && event.buttons) {
        this.#gaze.yaw += event.movementX * 0.004;
        this.#gaze.pitch = THREE.MathUtils.clamp(this.#gaze.pitch + event.movementY * 0.004, -1.5, 1.5);
      } else if (this.#grab) {
        const point = this.#ray(event).ray.intersectPlane(this.#grab.plane, new THREE.Vector3());
        if (point) this.#pull.copy(point).sub(this.#grab.from).clampLength(0, 3);
      } else if (!event.buttons) {
        canvas.style.cursor = !this.#gaze && !this.#gizmo.axis && this.#hit(event) ? 'grab' : '';
      }
    });
    const release = () => {
      if (!this.#grab) return;
      this.#grab = undefined;
      this.#orbit.enabled = true;
      canvas.style.cursor = '';
    };
    canvas.addEventListener('pointerup', (event) => {
      release();
      const { x, y } = this.#press ?? { x: Infinity, y: 0 };
      this.#press = undefined;
      // With more movement, it was the camera or the character that was meant.
      const bone = Math.hypot(event.x - x, event.y - y) < STILL ? this.#jointAt(event) : undefined;
      if (bone === undefined) return;
      if (this.#picking) this.#picking.pick(this.#nameOf(bone)!);
      else this.#studio.chooseChain(bone);
    });
    canvas.addEventListener('pointercancel', release);
  }

  #hit(event: PointerEvent) {
    return this.#version < 0 ? undefined : this.#ray(event).intersectObject(this.#mesh)[0]?.point;
  }

  /** What a bone is called where bones are chosen. */
  #nameOf(bone: number) {
    const { human, name } = this.#avatar.model!.bones[bone]!;
    return this.#picking ? this.#picking.bones[bone] : (human ?? name);
  }

  /** The bone whose joint is next to the pointer. */
  #jointAt(event: PointerEvent) {
    const { left, top, width, height } = this.#canvas.getBoundingClientRect();
    const places = this.#joints.geometry.getAttribute('position');
    let [nearest, bone]: [number, number | undefined] = [REACH, undefined];
    for (let i = 0; i < places.count; i++) {
      const { x, y } = new THREE.Vector3().fromBufferAttribute(places, i).applyMatrix4(this.#body.matrixWorld).project(this.#camera);
      const distance = Math.hypot(left + ((x + 1) / 2) * width - event.clientX, top + ((1 - y) / 2) * height - event.clientY);
      if (distance < nearest) [nearest, bone] = [distance, this.#shown!.bones[i]];
    }
    return bone;
  }

  #ray(event: PointerEvent) {
    const { left, top, width, height } = this.#canvas.getBoundingClientRect();
    const ray = new THREE.Raycaster();
    const point = new THREE.Vector2(((event.clientX - left) / width) * 2 - 1, 1 - ((event.clientY - top) / height) * 2);
    ray.setFromCamera(point, this.#camera);
    return ray;
  }

  #resize() {
    const { clientWidth, clientHeight } = this.#canvas.parentElement!;
    this.#renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
    this.#renderer.setSize(clientWidth, clientHeight);
    this.#camera.aspect = clientWidth / Math.max(clientHeight, 1);
    this.#camera.updateProjectionMatrix();
  }
}

const round = (value: number, digits: number) => Number(value.toFixed(digits));

/** Draws something over everything else. */
function overlay<T extends THREE.Object3D & { material: THREE.Material }>(order: number, shown: T) {
  Object.assign(shown.material, { transparent: true, depthTest: false, fog: false });
  shown.frustumCulled = false;
  shown.renderOrder = order;
  return shown;
}

/** Makes room for points that `place` puts on bones. */
function follow(shown: THREE.Object3D & { geometry: THREE.BufferGeometry }, points: Point[]) {
  const places = new Float32Array(points.length * 3);
  shown.geometry.dispose();
  if (shown.geometry instanceof LineSegmentsGeometry) shown.geometry = new LineSegmentsGeometry().setPositions(places);
  else shown.geometry.setAttribute('position', new THREE.BufferAttribute(places, 3));
  shown.userData.points = points;
  shown.visible = points.length > 0;
}

function place(shown: THREE.Object3D & { geometry: THREE.BufferGeometry }, matrices: Float32Array) {
  const points = shown.userData.points as Point[];
  if (!shown.visible || !points.length) return;
  // Thick lines keep both ends of a line in one buffer.
  const places = shown.geometry instanceof LineSegmentsGeometry ? (shown.geometry.getAttribute('instanceStart') as THREE.InterleavedBufferAttribute).data : (shown.geometry.getAttribute('position') as THREE.BufferAttribute);
  points.forEach(([bone, [x, y, z] = [0, 0, 0]], i) => {
    const m = matrices.subarray(bone * 16, bone * 16 + 16);
    for (let k = 0; k < 3; k++) places.array[i * 3 + k] = m[k]! * x + m[k + 4]! * y + m[k + 8]! * z + m[k + 12]!;
  });
  places.needsUpdate = true;
}

/** A capsule between two points, or a sphere if they are the same. */
function capsule(from: Vector, to: Vector, radius: number) {
  const [start, end] = [new THREE.Vector3(...from), new THREE.Vector3(...to)];
  const along = end.clone().sub(start);
  const shape = new THREE.CapsuleGeometry(radius, along.length(), 6, 16);
  shape.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), along.normalize().lengthSq() ? along : new THREE.Vector3(0, 1, 0)));
  return shape.translate(...start.add(end).divideScalar(2).toArray());
}

/** A piece of an endless plane through `from` that faces `to`. */
function plane(from: Vector, to: Vector) {
  const up = new THREE.Vector3(...to).sub(new THREE.Vector3(...from)).normalize();
  return new THREE.PlaneGeometry(0.4, 0.4).applyQuaternion(new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 0, 1), up)).translate(...from);
}

function jointMaterial(size: number) {
  return new THREE.PointsMaterial({ size, sizeAttenuation: false, map: DISC });
}

function markMaterial(through: boolean) {
  return new THREE.MeshBasicMaterial({
    transparent: true,
    depthTest: !through,
    depthWrite: false,
    side: through ? THREE.FrontSide : THREE.DoubleSide,
    polygonOffset: true,
    polygonOffsetFactor: -1,
    fog: false,
  });
}

function imageTexture(pixels: Uint8Array, width: number, height: number, space: THREE.ColorSpace) {
  const texture = new THREE.DataTexture(pixels, width, height);
  texture.colorSpace = space;
  texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
  texture.magFilter = THREE.LinearFilter;
  texture.minFilter = THREE.LinearMipmapLinearFilter;
  texture.generateMipmaps = true;
  texture.anisotropy = 8;
  texture.needsUpdate = true;
  return texture;
}

/** White with a dark rim, to show on every colour. */
const DISC = disc(32);
function disc(size: number) {
  const pixels = new Uint8ClampedArray(size * size * 4);
  for (let i = 0; i < size * size; i++) {
    const distance = Math.hypot((i % size) - size / 2 + 0.5, Math.floor(i / size) - size / 2 + 0.5);
    const light = (size * 0.36 - distance) * 255;
    pixels.set([light, light, light, (size / 2 - distance) * 255], i * 4);
  }
  return imageTexture(new Uint8Array(pixels.buffer), size, size, THREE.SRGBColorSpace);
}

/** Cameras look along Z here, and the other way in three.js. */
const TURNED = new THREE.Matrix4().makeRotationY(Math.PI);
const TOON_STEPS = new THREE.DataTexture(new Uint8Array([150, 255]), 2, 1, THREE.RedFormat);
TOON_STEPS.needsUpdate = true;

type TextureOf = (image: number | null, space: THREE.ColorSpace) => THREE.Texture | null;

function surface(material: Material, texture: TextureOf): THREE.Material {
  const [r, g, b, opacity] = material.color;
  const common = {
    color: new THREE.Color().setRGB(r, g, b, THREE.SRGBColorSpace),
    map: texture(material.texture, THREE.SRGBColorSpace),
    side: material.doubleSided ? THREE.DoubleSide : THREE.FrontSide,
    alphaTest: material.cutoff,
    transparent: material.blend,
    opacity: material.blend ? opacity : 1,
    fog: false,
  };
  if (material.shading === 'unlit') return new THREE.MeshBasicMaterial(common);
  const lit = {
    ...common,
    emissive: new THREE.Color().setRGB(...material.emissive, THREE.SRGBColorSpace),
    emissiveMap: texture(material.emissiveTexture, THREE.SRGBColorSpace),
    normalMap: texture(material.normalTexture, THREE.NoColorSpace),
  };
  if (material.shading === 'toon') return new THREE.MeshToonMaterial({ ...lit, gradientMap: TOON_STEPS });
  return new THREE.MeshStandardMaterial({ ...lit, roughness: 0.75 });
}
