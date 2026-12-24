// The viewport: draws the engine's vertices with three.js and handles the camera, dragging and the gizmo.
import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { TransformControls } from 'three/addons/controls/TransformControls.js';
import type { Avatar } from './avatar';
import { boneIndex, type Material, type Prop, type Vector } from './engine';
import { pose, STANCES } from './poses';
import type { Gizmo, Highlight, Studio, View } from './studio.svelte';

/** Flags of the engine's draws, see `view` in crates/sona/src/instance.rs. */
const VIEW_FLAGS: Record<View, number> = { full: 1, eyes: 2, arms: 4 };
const VERTEX_FLOATS = 8;
const GRID_CELL = 0.5;
const DEGREES = 180 / Math.PI;

type Placement = Pick<Prop, 'position' | 'rotation' | 'scale'>;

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
  #gizmo: TransformControls;
  /** Follows the bone that carries the selected prop. */
  #socket = new THREE.Group();
  #handle = new THREE.Object3D();
  #prop?: Prop;
  /** Scale of the prop when the author took hold of the gizmo. */
  #firstScale = 1;
  #carrier = -1;

  #version = -1;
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
    this.#body.add(this.#mesh, ...this.#markMeshes, this.#socket);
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
    this.#markMaterials.forEach((material) => material.color.set(accentColor));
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

  setHighlight(highlight?: Highlight) {
    const triangles = highlight ? this.#avatar.preview?.triangles(highlight.kind, highlight.name) : undefined;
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
      const { pose: name, view } = this.#studio;
      this.#time += dt;
      const { speed, airborne } = STANCES[name] ?? { speed: 0, airborne: false };
      this.#travel += speed * dt;
      preview.setStance(speed, airborne);
      if (!this.#grab) this.#pull.multiplyScalar(Math.exp(-dt * 9));
      const root = new THREE.Matrix4().makeTranslation(this.#pull.x, this.#pull.y, this.#pull.z + this.#travel);
      preview.update(pose(name, this.#time, view === 'arms'), new Float32Array(root.elements), dt);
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

    for (const material of this.#mesh.material) {
      for (const value of Object.values(material)) if (value instanceof THREE.Texture && value !== TOON_STEPS) value.dispose();
      material.dispose();
    }
    const textures = new Map<string, THREE.Texture>();
    const texture = (index: number | null, space: THREE.ColorSpace) => {
      if (index === null) return null;
      const key = `${index}${space}`;
      const [width, height] = model.images[index]!;
      if (!textures.has(key)) textures.set(key, imageTexture(preview.image(index).slice(), width, height, space));
      return textures.get(key)!;
    };
    this.#mesh.material = model.materials.map((material) => surface(material, texture));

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
      if (views & VIEW_FLAGS[this.#studio.view]) this.#geometry.addGroup(first, count, material);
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
      const hit = this.#gizmo.axis ? undefined : this.#hit(event);
      if (!hit) return;
      canvas.setPointerCapture(event.pointerId);
      const facing = this.#camera.getWorldDirection(new THREE.Vector3());
      this.#grab = { plane: new THREE.Plane().setFromNormalAndCoplanarPoint(facing, hit), from: hit.sub(this.#pull) };
      this.#orbit.enabled = false;
      canvas.style.cursor = 'grabbing';
    });
    canvas.addEventListener('pointermove', (event) => {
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
    canvas.addEventListener('pointerup', release);
    canvas.addEventListener('pointercancel', release);
  }

  #hit(event: PointerEvent) {
    return this.#version < 0 ? undefined : this.#ray(event).intersectObject(this.#mesh)[0]?.point;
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
