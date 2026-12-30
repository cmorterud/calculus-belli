// All world positions arrive relative to the camera, which sits at the origin.

struct Globals {
    view_proj: mat4x4<f32>,
    // viewport width and height, then the size-to-distance ratios where units are fully dots and fully cubes.
    viewport_lod: vec4<f32>,
    // camera-relative position of the terrain grid's first vertex, then camera height, cell size.
    terrain_origin: vec4<f32>,
    // first sample, sample step, and samples per side.
    terrain_grid: vec4<i32>,
    // selection box in clip space: min x, min y, max x, max y.
    selection_box: vec4<f32>,
    // terrain height scale, display scale factor, fog texture coordinates per height sample, water level.
    terrain_scale: vec4<f32>,
    // seconds of wall time, for waves, the terrain grid's samples a side, how strongly sight is
    // washed pale, then the quality: 0 for low, 1 for high.
    water: vec4<f32>,
    // The terrain's level of detail (tiles.rs): how far away a full-detail cell shrinks to a few
    // pixels on screen (0 for full detail everywhere), how near the water's edge the ground
    // stays at full detail and how far each coarser level after that is, and 1 if the shore
    // limits the detail at all.
    lod: vec4<f32>,
    // Bloom (bloom.rs): 1 while the scene is drawn untoned into bloom's bright target, which
    // tones it after its glow is added, then how much brighter glowing parts are drawn.
    post: vec4<f32>,
    // From clip space back to camera-relative directions, for the sky.
    inverse_view_proj: mat4x4<f32>,
    // Light thrown by explosions: each one's camera-relative position and reach, then its
    // color; as many as post.z says (blast_light).
    lights: array<vec4<f32>, 8>,
    light_colors: array<vec4<f32>, 8>,
    // From camera-relative positions to the sun's shadow map (sun.rs): x and y across it from
    // -1 to 1, z its depth from 0 to 1. sun_map.x is 1 while the map is drawn, then its texel
    // size in world units, and where its edge begins to fade, as a share of its half width.
    sun_view_proj: mat4x4<f32>,
    sun_map: vec4<f32>,
};

// The light explosions throw on a surface at a camera-relative point facing `normal`: bright
// close by, gone at each one's reach, and some even on faces turned a little away, as a blast's
// fireball is broad.
fn blast_light(relative: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    var total = vec3<f32>(0.0);
    let count = u32(globals.post.z);
    for (var index = 0u; index < count; index = index + 1u) {
        let light = globals.lights[index];
        let toward = light.xyz - relative;
        let near = max(1.0 - dot(toward, toward) / (light.w * light.w), 0.0);
        if (near > 0.0) {
            let facing = clamp(dot(normal, normalize(toward)) * 0.75 + 0.25, 0.0, 1.0);
            total = total + globals.light_colors[index].rgb * (near * near * near * facing);
        }
    }
    return total;
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var heights: texture_2d<i32>;
@group(0) @binding(2) var fog_texture: texture_2d<f32>;
@group(0) @binding(3) var fog_sampler: sampler;
// How far each point is from the water's edge (shore.rs), sampled with the fog's sampler.
@group(0) @binding(4) var shore_texture: texture_2d<f32>;
// The small waves' slopes east and north (waves.rs), tiled.
@group(0) @binding(5) var wave_texture: texture_2d<f32>;
@group(0) @binding(6) var wave_sampler: sampler;
// How the light falls on the ground (land.rs): sunlight, openness to the sky, dampness. Sampled
// with the fog's sampler.
@group(0) @binding(7) var land_texture: texture_2d<f32>;
// The ground's close-up patterns (detail.rs): grass, soil, rock, sand. Tiled with the waves'
// sampler.
@group(0) @binding(8) var detail_texture: texture_2d<f32>;
// The ground's slopes east and north, its creases and its height (relief.rs), with smaller
// copies for the far distance. Sampled with the fog's sampler.
@group(0) @binding(10) var relief_texture: texture_2d<f32>;
// Each block of the terrain grid's level of detail this frame (tiles.rs).
@group(0) @binding(11) var block_levels: texture_2d<u32>;
// How far each block's ground strays from its true heights when drawn coarser, per step of
// detail, a texel a block at its middle (tiles.rs). Sampled with the fog's sampler.
@group(0) @binding(12) var stray_texture: texture_2d<f32>;
// A tile of random values for smooth noise (`value_noise`), repeating, sampled with the waves'
// sampler.
@group(0) @binding(13) var noise_texture: texture_2d<f32>;
const NOISE_SIDE: f32 = 256.0;
// The ground's patterns from play height, and where each kind of ground lies (ground.rs). Tiled
// with the waves' sampler.
@group(0) @binding(14) var pattern_texture: texture_2d<f32>;
@group(0) @binding(15) var field_texture: texture_2d<f32>;
// The depth of what is nearest the sun across the map round the camera (sun.rs), for units to
// shadow each other and themselves. In its own group, as it is drawn while group 0 is bound.
@group(1) @binding(0) var sun_depth: texture_depth_2d;
@group(1) @binding(1) var sun_sampler: sampler_comparison;

// The map's climate (climate.rs): the colors of its ground, water and sky, in linear light.
struct Climate {
    grass_low: vec4<f32>,
    grass_high: vec4<f32>,
    grass_dry: vec4<f32>,
    grass_lush: vec4<f32>,
    // Bare earth, and how much more of the ground is bare than in the temperate climate.
    dirt: vec4<f32>,
    dirt_damp: vec4<f32>,
    rock: vec4<f32>,
    rock_warm: vec4<f32>,
    // Sand, and the height the ground is a salt pan of it up to, or 0 for none.
    sand: vec4<f32>,
    pebble: vec4<f32>,
    // Light from the open sky above and from the ground below, and from the sun.
    sky: vec4<f32>,
    ground_bounce: vec4<f32>,
    sun: vec4<f32>,
    // How much of each color water takes away per unit of depth.
    absorption: vec4<f32>,
    water_deep: vec4<f32>,
    // The sky the water reflects, at the horizon and overhead.
    sky_horizon: vec4<f32>,
    sky_zenith: vec4<f32>,
    // The haze far off in low views, and how thick it is.
    haze: vec4<f32>,
};
@group(0) @binding(9) var<uniform> climate: Climate;

// The wind, which the clouds drift with and which runs across the grass: from the
// south-west, along the long swells.
const WIND: vec2<f32> = vec2<f32>(0.83, 0.55);
// How far across a cloud's shadow is, in world units, how fast clouds drift, in units a
// second, and how much of the sun's light a cloud takes away.
const CLOUD_SIZE: f32 = 520.0;
const CLOUD_SPEED: f32 = 9.0;
const CLOUD_SHADE: f32 = 0.38;
// Cloud shadows fade out between these camera heights, so that far zoom stays quiet.
const CLOUD_FADE_NEAR: f32 = 2500.0;
const CLOUD_FADE_FAR: f32 = 7000.0;

// How much of the sun's light reaches a point on the map past the clouds: 1 in the clear,
// down to 1 - CLOUD_SHADE under a cloud.
fn cloud_light(world: vec2<f32>) -> f32 {
    let shown = 1.0 - smoothstep(CLOUD_FADE_NEAR, CLOUD_FADE_FAR, globals.terrain_origin.z);
    if (shown <= 0.0) {
        return 1.0;
    }
    let at = (world - WIND * globals.water.x * CLOUD_SPEED) / CLOUD_SIZE;
    var cover = value_noise(at);
    if (high_quality()) {
        cover = cover * 0.65 + value_noise(at * 2.3 + vec2<f32>(17.0, 5.0)) * 0.35;
    }
    return 1.0 - CLOUD_SHADE * smoothstep(0.5, 0.72, cover) * shown;
}

// How far off haze begins, how far beyond that it thickens over, in world units, and how much
// of the color it takes at most.
const HAZE_START: f32 = 1800.0;
const HAZE_DISTANCE: f32 = 7000.0;
const HAZE_MOST: f32 = 0.45;

// A color seen at camera-relative `relative`, through the haze: only looking low across the
// land, never from above, so that it gives orbit views depth and leaves the top-down view clear.
fn hazed(color: vec3<f32>, relative: vec3<f32>) -> vec3<f32> {
    let distance = length(relative);
    let down = -relative.z / max(distance, 0.001);
    let amount = (1.0 - exp(-max(distance - HAZE_START, 0.0) / HAZE_DISTANCE)) * (1.0 - smoothstep(0.2, 0.55, down)) * HAZE_MOST * climate.haze.w;
    return mix(color, climate.haze.rgb, clamp(amount, 0.0, 0.8));
}

// What is seen looking along `direction` where nothing of the map is: the sky above the
// horizon, from the haze's color at the horizon up to the climate's sky overhead, and below it
// the dark round the map, which brightens to the haze towards the horizon, so that the map's far
// edge in a low view meets the sky in haze rather than at a dark line.
const BEYOND_DARK: f32 = 0.025;
fn beyond_the_map(direction: vec3<f32>) -> vec3<f32> {
    let rise = direction.z;
    if (rise >= 0.0) {
        return mix(climate.haze.rgb, climate.sky_zenith.rgb, sqrt(smoothstep(0.0, 0.3, rise)) * 0.8);
    }
    return mix(climate.haze.rgb, climate.haze.rgb * BEYOND_DARK, smoothstep(0.0, 0.3, -rise));
}

// How far in from the map's edge the ground fades into the dark round it, as a share of the
// map's side, and at least and at most in world units.
const EDGE_FADE_SHARE: f32 = 0.025;
const EDGE_FADE_LEAST: f32 = 150.0;
const EDGE_FADE_MOST: f32 = 800.0;

// A color on the map at camera-relative `relative` and map point `world`, as it is seen: through
// the haze, and fading into what is beyond the map near its edge, so that the map ends softly.
fn as_seen(color: vec3<f32>, relative: vec3<f32>, world: vec2<f32>) -> vec3<f32> {
    let side = f32(globals.terrain_grid.w - 1) * globals.terrain_origin.w;
    let fade = clamp(side * EDGE_FADE_SHARE, EDGE_FADE_LEAST, EDGE_FADE_MOST);
    let inside = min(min(world.x, world.y), side - max(world.x, world.y));
    let edge = 1.0 - smoothstep(0.0, fade, inside);
    let seen = hazed(color, relative);
    if (edge <= 0.0) {
        return seen;
    }
    return mix(seen, beyond_the_map(normalize(relative)), edge * edge);
}

// A gentle film curve: colors up to the knee stay as they are, and brighter ones roll off
// towards white instead of clipping, so that sun glints and foam keep their shape.
const TONE_KNEE: f32 = 0.6;

fn film_tone(color: vec3<f32>) -> vec3<f32> {
    let over = max(color - vec3<f32>(TONE_KNEE), vec3<f32>(0.0));
    let rolled = vec3<f32>(TONE_KNEE) + (1.0 - TONE_KNEE) * (vec3<f32>(1.0) - exp(-over / (1.0 - TONE_KNEE)));
    return select(color, rolled, color > vec3<f32>(TONE_KNEE));
}

// The film curve, unless bloom tones the scene after adding its glow.
fn tone(color: vec3<f32>) -> vec3<f32> {
    let printed = graded(color);
    if (globals.post.x > 0.5) {
        return printed;
    }
    return film_tone(printed);
}

// The print: a little more contrast about a middle grey, so that shade is properly dark and sunlit
// ground bright, and richer colors.
const GRADE_CONTRAST: f32 = 1.26;
const GRADE_MIDDLE: f32 = 0.2;
const GRADE_RICHER: f32 = 1.14;

fn graded(color: vec3<f32>) -> vec3<f32> {
    let contrasted = pow(max(color, vec3<f32>(0.0)) / GRADE_MIDDLE, vec3<f32>(GRADE_CONTRAST)) * GRADE_MIDDLE;
    let grey = dot(contrasted, vec3<f32>(0.2126, 0.7152, 0.0722));
    return max(mix(vec3<f32>(grey), contrasted, GRADE_RICHER), vec3<f32>(0.0));
}

// A color meant to show on screen as it is, such as a far unit's dot: with bloom on, the film
// curve undone, so that bloom's toning gives it back. Up to just under where it would glow.
const ON_SCREEN_MOST: f32 = 0.85;

fn on_screen(color: vec3<f32>) -> vec3<f32> {
    if (globals.post.x < 0.5) {
        return color;
    }
    let shown = min(color, vec3<f32>(ON_SCREEN_MOST));
    let over = -(1.0 - TONE_KNEE) * log(vec3<f32>(1.0) - (shown - vec3<f32>(TONE_KNEE)) / (1.0 - TONE_KNEE));
    return select(shown, vec3<f32>(TONE_KNEE) + over, shown > vec3<f32>(TONE_KNEE));
}

fn high_quality() -> bool {
    return globals.water.w > 0.5;
}

// Where the sun shines from: a little under halfway up, from the east-south-east, so that shadows
// fall long enough to show each unit's shape from above, and a little behind the camera,
// which looks north, so that the faces of units and buildings that face it are lit, not only
// their tops. Until 2026-11-20 it shone from the north-east, behind them, and every wall facing
// the camera stood in shade.
const LIGHT: vec3<f32> = vec3<f32>(0.699, -0.311, 0.644);

// ---- Units, projectiles, and obstacles ----

// Materials, as the meshes tag their vertices.
const TRIM: u32 = 0u;
const HULL: u32 = 1u;
const METAL: u32 = 2u;
const GLOW: u32 = 3u;
const PANEL: u32 = 4u;
const GLASS: u32 = 5u;
// How much of the body's color a recessed panel keeps.
const PANEL_SHADE: f32 = 0.55;
// Glass: a dark blue-green tint, in linear light.
const GLASS_COLOR: vec3<f32> = vec3<f32>(0.012, 0.03, 0.045);
// How parts move, as flags above the material (meshes.rs, `motion`).
const MATERIAL_MASK: u32 = 0xffu;
const OPENNESS_SHIFT: u32 = 24u;
// How much of the sun's light crowded corners lose, beside the sky's.
const SUN_OCCLUSION: f32 = 0.6;
// How brightly edges facing away from the eye catch the light, close up and from further out,
// and the distances, in world units, between which it grows.
const RIM_NEAR: f32 = 0.10;
const RIM_FAR: f32 = 0.35;
const RIM_NEAR_DISTANCE: f32 = 300.0;
const RIM_FAR_DISTANCE: f32 = 1100.0;
const SPIN: u32 = 256u;
const SWING: u32 = 512u;
const RECOIL: u32 = 1024u;
const FLASH: u32 = 2048u;
const PULSE: u32 = 4096u;
const DOOR: u32 = 8192u;
const ARM: u32 = 16384u;
const FOREARM: u32 = 32768u;
const TREAD: u32 = 65536u;
const SWAY: u32 = 131072u;
const SLIDE: u32 = 1048576u;
const STONE: u32 = 2097152u;
const TROT: u32 = 4194304u;
// How the shape weathers (meshes::Shape::wear), in two bits from WEAR_SHIFT.
const WEAR_SHIFT: u32 = 18u;
const WEAR_NONE: u32 = 0u;
const WEAR_GROUND: u32 = 1u;
const WEAR_SEA: u32 = 2u;
const WEAR_SEAMS: u32 = 3u;
// The bit of an instance's marks that says it is a vehicle's or ship's (instances::MARKS_MOBILE).
const MARKS_MOBILE: u32 = 256u;
// How far up an instance's marks hold how much health its unit has left, in 255ths.
const MARKS_HEALTH_SHIFT: u32 = 16u;
// How far up an instance's marks hold how its faction draws it (instances::MARKS_STYLE_SHIFT),
// and the Survey Directorate's style (instances::STYLE_SURVEY).
const MARKS_STYLE_SHIFT: u32 = 24u;
const STYLE_SURVEY: u32 = 1u;
const STYLE_BREAKERS: u32 = 2u;
// The bit of an output's material that says the part is the Survey Directorate's: sealed
// ceramic with no plates, bolts or chips, gold foil for panels, black glass phased arrays,
// and a thin inset line of light round its body.
const SURVEY: u32 = 67108864u;
// The bits that say it is a leafy part of a tree or bush, and bare stone.
const LEAVES: u32 = 134217728u;
// Painted in the Garrison Corps' livery, or the Breakers' Union's (LIVERY_*).
const GARRISON: u32 = 536870912u;
const BREAKERS: u32 = 1073741824u;
const BARE_STONE: u32 = 268435456u;
// The Directorate's matte sensor-gold foil (#C9A24E), black glass (#0E1114), and the dots of
// its phased arrays, in linear light, with how many dots to a plate.
const SURVEY_GOLD: vec3<f32> = vec3<f32>(0.584, 0.356, 0.077);
const SURVEY_GLASS: vec3<f32> = vec3<f32>(0.0044, 0.0060, 0.0080);
const SURVEY_DOTS: vec3<f32> = vec3<f32>(0.10, 0.12, 0.15);
const SURVEY_DOT_PITCH: f32 = 9.0;
const CERAMIC_WHITE: f32 = 0.8;
// The inset light line: how far up the body's box, its half height there, and its light.
const SURVEY_LINE_RISE: f32 = 0.44;
const SURVEY_LINE_HALF: f32 = 0.012;
const SURVEY_LINE_LIGHT: vec3<f32> = vec3<f32>(0.75, 0.86, 1.0);
// Track links along a vehicle's length (ride::LINKS), how dark the gaps between them are, and
// how far apart on screen, in links a pixel, the pattern has faded to its mean.
const TREAD_LINKS: f32 = 14.0;
const TREAD_GAP_SHADE: f32 = 0.55;
const TREAD_FADE: vec2<f32> = vec2<f32>(0.25, 0.5);
// An engineer's shoulder, in its shape's own space (forward, up), and how far its arm folds
// when stowed, in radians, at the shoulder and the elbow: meshes::ENGINEER_SHOULDER and
// meshes::ENGINEER_FOLD.
const ENGINEER_SHOULDER: vec2<f32> = vec2<f32>(-0.12, 0.06);
const ENGINEER_FOLD: vec2<f32> = vec2<f32>(1.75, -1.85);
const TAU: f32 = 6.2831853;
// How far a leg swings either way, in radians, and how far a gun kicks back, as a share of the unit.
const SWING_ANGLE: f32 = 0.45;
const FOOT_LIFT: f32 = 0.22;
const TROT_REACH: f32 = 0.7;
const RECOIL_DISTANCE: f32 = 0.09;
// A muzzle flash's color, in linear light, and how bright pulsing lights are while idle.
const FLASH_COLOR: vec3<f32> = vec3<f32>(1.0, 0.75, 0.3);
const IDLE_GLOW: f32 = 0.3;
// Dark gunmetal, the same for every unit.
const GUNMETAL: vec3<f32> = vec3<f32>(0.20, 0.21, 0.23);

struct InstanceInput {
    @location(2) m0: vec4<f32>,
    @location(3) m1: vec4<f32>,
    @location(4) m2: vec4<f32>,
    @location(5) m3: vec4<f32>,
    @location(6) color: vec4<f32>,
    @location(7) hull: vec4<f32>,
    @location(8) glow: vec4<f32>,
    // A hull number from 10 to 99 in the low byte, with MARKS_MOBILE set for a vehicle or ship
    // (instances::marks); 0 for nothing painted.
    @location(11) marks: u32,
};

struct UnitOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) albedo: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) relative: vec3<f32>,
    @location(3) @interpolate(flat) material: u32,
    // 0 for a lit shape, up to 1 for a flat tactical dot.
    @location(4) morph: f32,
    // How open the surface is to the sky, from the mesh: less where parts crowd one another.
    @location(5) openness: f32,
    // How much sun reaches the unit past the hills, and how open it is to the sky, from the
    // land map under it: the same for the whole unit.
    @location(6) land: vec2<f32>,
    // A track's or wheel's place along its links, which crawl as it drives, and 1 if it is
    // one, 0 otherwise.
    @location(7) tread: vec2<f32>,
    // Where the point is on the shape, in armor plates from its middle (`PLATE_SHARE`), along
    // its own right, forward and up, then how far up its box it is, from 0 at the foot to 1 at
    // the top. For the panel seams, grime and markings, which stay put on the shape as it moves.
    @location(8) body: vec4<f32>,
    // Where the point is across its flat face either way, 0 in the middle and 1 or -1 on a hard
    // edge (meshes::MeshVertex::edge).
    @location(9) edge: vec2<f32>,
};

struct Animated {
    position: vec3<f32>,
    normal: vec3<f32>,
};

// Turns a point and its normal about the line through `pivot` running across the shape (along
// x), by `angle`, from forward towards up.
fn pitched(moved: Animated, pivot: vec2<f32>, angle: f32) -> Animated {
    let c = cos(angle);
    let s = sin(angle);
    let arm = moved.position.yz - pivot;
    let turned = pivot + vec2<f32>(arm.x * c - arm.y * s, arm.x * s + arm.y * c);
    let normal = vec2<f32>(moved.normal.y * c - moved.normal.z * s, moved.normal.y * s + moved.normal.z * c);
    return Animated(vec3<f32>(moved.position.x, turned), vec3<f32>(moved.normal.x, normal));
}

// A leg's angle forward of straight down, and how far its foot is lifted from 0 to 1, at
// `phase` through its stride: the first half planted, sweeping back evenly from SWING_ANGLE
// ahead to as far behind, the second lifted and swinging forward again. render::instances
// works out the same to lower the body as the planted leg leans.
fn gait(phase: f32) -> vec2<f32> {
    let through = fract(phase);
    if (through < 0.5) {
        return vec2<f32>(SWING_ANGLE * (1.0 - 4.0 * through), 0.0);
    }
    let swing = (through - 0.5) * 2.0;
    return vec2<f32>(SWING_ANGLE * (2.0 * smoothstep(0.0, 1.0, swing) - 1.0), sin(swing * 3.1415927));
}

// Moves a vertex of a moving part, in the shape's own space, by the instance's phase (the
// hull color's last byte) and action (the glow's last byte).
fn animate(position: vec3<f32>, normal: vec3<f32>, flags: u32, pivot: vec3<f32>, instance: InstanceInput) -> Animated {
    let phase = instance.hull.a;
    let action = instance.glow.a;
    var point = position;
    var turned = normal;
    if ((flags & SPIN) != 0u) {
        let angle = phase * TAU;
        let c = cos(angle);
        let s = sin(angle);
        let arm = point.xy - pivot.xy;
        point = vec3<f32>(pivot.xy + vec2<f32>(arm.x * c - arm.y * s, arm.x * s + arm.y * c), point.z);
        turned = vec3<f32>(turned.x * c - turned.y * s, turned.x * s + turned.y * c, turned.z);
    }
    if ((flags & TROT) != 0u) {
        // One leg of three or four, in step with the one across the corner (a third, behind on
        // the middle, with the left). It leans from its top and
        // its foot stays level, so that feet planted ahead and behind both keep to the ground.
        let step = gait(phase + select(0.0, 0.5, pivot.x * pivot.y > 0.0));
        let below = max(pivot.z - point.z, 0.0);
        point.y += sin(step.x) * action * TROT_REACH * below;
        point.z += step.y * action * FOOT_LIFT * below;
    } else if ((flags & SWING) != 0u) {
        // Each leg swings about its hip, half a stride apart from the other, by how much the
        // walker is walking (the action, for legs). Planted, a foot sweeps back at the pace
        // the walker goes; lifted, it swings forward again.
        let side = select(0.0, 0.5, pivot.x > 0.0);
        let step = gait(phase + side);
        let angle = step.x * action;
        let c = cos(angle);
        let s = sin(angle);
        let arm = point.yz - pivot.yz;
        let swung = pivot.yz + vec2<f32>(arm.x * c - arm.y * s, arm.x * s + arm.y * c);
        // The knee bends as the foot lifts: the further down the leg, the higher it rises.
        let lift = step.y * action * FOOT_LIFT * max(pivot.z - point.z, 0.0);
        point = vec3<f32>(point.x, swung.x, swung.y + lift);
        turned = vec3<f32>(turned.x, turned.y * c - turned.z * s, turned.y * s + turned.z * c);
    }
    if ((flags & RECOIL) != 0u) {
        point.y -= action * RECOIL_DISTANCE;
        // A barrel is raised or lowered about its trunnion, the pivot, by the instance's pitch
        // (the model's first column's last component), in radians of the shape's own space.
        let pitch = instance.m0.w;
        if (pitch != 0.0) {
            let c = cos(pitch);
            let s = sin(pitch);
            let arm = point.yz - pivot.yz;
            let raised = pivot.yz + vec2<f32>(arm.x * c - arm.y * s, arm.x * s + arm.y * c);
            point = vec3<f32>(point.x, raised.x, raised.y);
            turned = vec3<f32>(turned.x, turned.y * c - turned.z * s, turned.y * s + turned.z * c);
        }
    }
    if ((flags & FLASH) != 0u) {
        // Only in the first moments after a shot, and gone to nothing otherwise.
        point = pivot + (point - pivot) * smoothstep(0.55, 0.95, action);
    }
    if ((flags & SLIDE) != 0u) {
        // A crane runs out along its rails, the pivot, and back again once a phase, only while
        // the structure works (its working lights' pulse, the action, never drops to nothing).
        let working = select(0.0, 1.0, action > 0.0);
        point = point + pivot * (0.5 - 0.5 * cos(phase * TAU)) * working;
    }
    if ((flags & DOOR) != 0u) {
        // A door's pivot is the way it slides, and how far when fully open.
        point = point + pivot * action;
    }
    if ((flags & (ARM | FOREARM)) != 0u) {
        // An engineer's arm, folded by one less its reach (the model's second column's last
        // component): a forearm at its elbow first, then either part at the shoulder.
        let fold = 1.0 - clamp(instance.m1.w, 0.0, 1.0);
        var moved = Animated(point, turned);
        if ((flags & FOREARM) != 0u) {
            moved = pitched(moved, pivot.yz, fold * ENGINEER_FOLD.y);
            moved = pitched(moved, ENGINEER_SHOULDER, fold * ENGINEER_FOLD.x);
        } else {
            moved = pitched(moved, pivot.yz, fold * ENGINEER_FOLD.x);
        }
        point = moved.position;
        turned = moved.normal;
    }
    return Animated(point, turned);
}

// How far a tree bends, in radians: a little always, more in the gusts the grass shows as
// they pass (the same field, `shade_terrain`'s wind), and a quicker flutter across the wind.
const SWAY_REST: f32 = 0.015;
const SWAY_GUST: f32 = 0.05;
const SWAY_FLUTTER: f32 = 0.012;

// How far a point of a tree or bush `rise` up it, from 0 at its foot to 1 at its top, moves
// with the wind, in world units, for a tree `height` tall standing at camera-relative
// `center`: further the higher it is, as a stem bends.
fn sway(rise: f32, center: vec3<f32>, height: f32) -> vec3<f32> {
    let world = world_from_relative(center.xy);
    let time = globals.water.x;
    let along = dot(world, WIND);
    let across = dot(world, vec2<f32>(-WIND.y, WIND.x));
    let gust = value_noise(vec2<f32>(along / 28.0 - time * 0.3, across / 90.0));
    let lean = SWAY_REST + SWAY_GUST * gust + SWAY_FLUTTER * sin(time * 2.1 + along * 0.37 + across * 0.23);
    let bend = rise * rise * height * lean;
    return vec3<f32>(WIND * bend, 0.0);
}

// How far a shape has collapsed towards its tactical dot: 0 for a lit shape, 1 for a dot.
fn dot_morph(instance: InstanceInput, center: vec3<f32>, center_clip: vec4<f32>) -> f32 {
    let icon_px = instance.color.a * globals.terrain_scale.y;
    if (icon_px <= 0.0 || center_clip.w <= 0.0) {
        return 0.0;
    }
    let apparent_size = length(instance.m0.xyz) / max(length(center), 0.001);
    return 1.0 - smoothstep(globals.viewport_lod.z, globals.viewport_lod.w, apparent_size);
}

// Colors are chosen as they should look on screen, and lit in linear light.
fn to_linear(color: vec3<f32>) -> vec3<f32> {
    let low = color / 12.92;
    let high = pow((color + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(high, low, color <= vec3<f32>(0.04045));
}

@vertex
fn vs_unit(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(9) material: u32,
    @location(10) pivot: vec3<f32>,
    @location(12) edge: vec2<f32>,
    instance: InstanceInput,
) -> UnitOutput {
    let model = mat4x4<f32>(instance.m0, instance.m1, instance.m2, instance.m3);
    let center = instance.m3.xyz;
    let icon_px = instance.color.a * globals.terrain_scale.y;
    let kind = material & MATERIAL_MASK;
    let moved = animate(position, normal, material, pivot, instance);
    var relative = (model * vec4<f32>(moved.position, 1.0)).xyz;
    if ((material & SWAY) != 0u) {
        relative = relative + sway(position.z - pivot.z, center, length(instance.m2.xyz));
    }
    let cube_clip = globals.view_proj * vec4<f32>(relative, 1.0);
    let center_clip = globals.view_proj * vec4<f32>(center, 1.0);

    // Far units collapse to a screen-aligned dot with a minimum size. Rotating faces
    // flatten: the top and bottom become the dot's square, and the sides become lines.
    let morph = dot_morph(instance, center, center_clip);
    let corner = sign(position.xy);
    let offset = corner * icon_px * 2.0 / globals.viewport_lod.xy * center_clip.w;
    let dot_clip = vec4<f32>(center_clip.xy + offset, center_clip.z, center_clip.w);

    var albedo = instance.color.rgb;
    if (kind == HULL) {
        albedo = instance.hull.rgb;
    } else if (kind == PANEL) {
        albedo = instance.hull.rgb * PANEL_SHADE;
    } else if (kind == GLOW) {
        albedo = instance.glow.rgb;
    }
    var linear = to_linear(albedo);
    if (kind == TRIM) {
        // Team colors a touch deeper and richer, so that they read as matte paint.
        let grey = dot(linear, vec3<f32>(0.2126, 0.7152, 0.0722));
        linear = max(mix(vec3<f32>(grey), linear, TEAM_PAINT_RICHER) * TEAM_PAINT_DEEPER, vec3<f32>(0.0));
    }
    let style = (instance.marks >> MARKS_STYLE_SHIFT) & 3u;
    let survey = style == STYLE_SURVEY;
    let breakers = style == STYLE_BREAKERS;
    let garrison = style == 0u && instance.marks != 0u;
    if (kind == METAL) {
        linear = GUNMETAL * 0.32;
        if ((garrison || breakers) && (material & RECOIL) != 0u) {
            // Guns in bright steel, so that they stand out from the hull they are on.
            linear = GUN_STEEL;
        }
    } else if (kind == GLASS) {
        linear = select(GLASS_COLOR, SURVEY_GLASS, survey);
    } else if (kind == PANEL && survey) {
        linear = SURVEY_GOLD;
    } else if (kind == PANEL && garrison) {
        linear = GARRISON_COPPER;
    } else if (kind == PANEL && breakers) {
        linear = BREAKERS_PLUM;
    } else if (kind == HULL && survey) {
        // Ceramic a little short of white, so that light and shade show on it.
        linear = linear * CERAMIC_WHITE;
    }
    if ((material & FLASH) != 0u) {
        linear = FLASH_COLOR;
    } else if ((material & PULSE) != 0u) {
        linear = linear * mix(IDLE_GLOW, 1.0, instance.glow.a);
    }
    var out: UnitOutput;
    out.edge = edge;
    out.clip = mix(cube_clip, dot_clip, morph);
    // A dot is all team color.
    out.albedo = mix(linear, to_linear(instance.color.rgb), morph);
    out.relative = relative;
    // The material, how it weathers, and for a vehicle's or ship's hull its number and the row
    // of plates on its top that the number is painted in: a ship's foredeck, a vehicle's rear deck.
    let wear = (material >> WEAR_SHIFT) & 3u;
    out.material = kind | (wear << 8u) | select(0u, SURVEY, survey) | select(0u, GARRISON, garrison) | select(0u, BREAKERS, breakers);
    if ((material & SWAY) != 0u && kind == TRIM) {
        out.material = out.material | LEAVES;
    } else if ((material & STONE) != 0u) {
        out.material = out.material | BARE_STONE;
    }
    out.morph = morph;
    let size = vec3<f32>(length(instance.m0.xyz), length(instance.m1.xyz), length(instance.m2.xyz));
    // Shapes are drawn stretched, which leans what is square to a slope or a dome the other way.
    out.normal = (model * vec4<f32>(moved.normal / max(size * size, vec3<f32>(0.000001)), 0.0)).xyz * size.z;
    let plate = clamp(max(size.x, size.y) * PLATE_SHARE, PLATE_LEAST, PLATE_MOST);
    out.body = vec4<f32>(moved.position * size / plate, moved.position.z + 0.5);
    if ((instance.marks & MARKS_MOBILE) != 0u && kind == HULL && (wear == WEAR_GROUND || wear == WEAR_SEA) && !survey) {
        let row = select(-1, i32(floor(size.y * 0.47 / (plate * PLATE.y))), wear == WEAR_SEA);
        out.material = out.material | (u32(clamp(row + 16, 0, 31)) << 10u) | ((instance.marks & 0x7fu) << 15u);
    }
    // How badly the unit is hurt, from 0 down to SCORCHED_BELOW of its health to 15 at none, for
    // the scorching on its paint.
    let health = f32((instance.marks >> MARKS_HEALTH_SHIFT) & 0xffu) / 255.0;
    if (instance.marks != 0u && health < SCORCHED_BELOW) {
        out.material = out.material | (u32(round((1.0 - health / SCORCHED_BELOW) * 15.0)) << 22u);
    }
    out.openness = f32(material >> OPENNESS_SHIFT) / 255.0;
    // Each side's tracks crawl by how far that side has driven, packed into the model's third
    // column's last component: the left's in 255ths in the whole part, the right's in the fraction.
    out.tread = vec2<f32>(0.0);
    if ((material & TREAD) != 0u) {
        let packed = instance.m2.w;
        let crawled = select(fract(packed), floor(packed) / 255.0, position.x < 0.0);
        out.tread = vec2<f32>(position.y * TREAD_LINKS - crawled, 1.0);
    }
    // A unit in a hill's shadow is in it too, as is the ground it stands on, and a unit in a
    // valley sees less of the sky. Aircraft fly above both.
    let bottom = center - instance.m2.xyz * 0.5;
    let land = land_at(world_from_relative(bottom.xy));
    let aloft = smoothstep(UNIT_ALOFT_LOW, UNIT_ALOFT_HIGH, bottom.z - ground_at(bottom.xy));
    out.land = vec2<f32>(mix(land.r, 1.0, aloft) * cloud_light(world_from_relative(center.xy)), mix(mix(1.0, land.g, 0.6), 1.0, aloft));
    return out;
}

// The liveries: a hull is one color on top, which is most of what the camera sees, and a darker one
// down its sides, so that a unit stands off the ground and its shape reads from far away. Then each
// faction's second color, on hatches, vents and insets, always darker than any player's color so that it
// says nothing about whose the unit is, and its guns' steel. In linear light.
const GARRISON_TOP: vec3<f32> = vec3<f32>(0.34, 0.40, 0.46);
const GARRISON_SIDE: vec3<f32> = vec3<f32>(0.075, 0.095, 0.125);
const GARRISON_COPPER: vec3<f32> = vec3<f32>(0.40, 0.135, 0.018);
const BREAKERS_TOP: vec3<f32> = vec3<f32>(0.52, 0.47, 0.40);
const BREAKERS_SIDE: vec3<f32> = vec3<f32>(0.088, 0.046, 0.102);
const BREAKERS_PLUM: vec3<f32> = vec3<f32>(0.14, 0.04, 0.17);
const GUN_STEEL: vec3<f32> = vec3<f32>(0.24, 0.25, 0.27);

// Team paint: how much richer and how much darker than the team's color as chosen.
const TEAM_PAINT_RICHER: f32 = 1.06;
const TEAM_PAINT_DEEPER: f32 = 0.92;
// Armor plates: as wide as this share of the shape's longest side, in world units at least
// and at most, so that a hull carries a few large plates however big it is, and as high as
// this share of their width. Then the seams between them and how much of the paint's light a
// seam keeps, and a bolt in from each corner, all in plates.
const PLATE_SHARE: f32 = 0.3;
const PLATE_LEAST: f32 = 0.8;
const PLATE_MOST: f32 = 6.0;
const PLATE: vec2<f32> = vec2<f32>(1.0, 0.7);
const SEAM_WIDTH: f32 = 0.018;
const SEAM_SHADE: f32 = 0.55;
const BOLT_INSET: f32 = 0.07;
const BOLT_RADIUS: f32 = 0.02;
const BOLT_SHADE: f32 = 0.85;
// How far apart the lightest and darkest plates are, how many slots a vent has, and how dark they are.
const PLATE_VARIES: f32 = 0.34;
const VENT_SLOTS: f32 = 5.0;
const VENT_SHADE: f32 = 0.3;
// Beyond this distance seams and chips are far too small to see, and are not worked out.
const WEAR_FAR: f32 = 600.0;
// Dust and mud up a land unit's lower hull: how far up its box, and how much of the color at most.
const GRIME_HEIGHT: f32 = 0.38;
const GRIME_MOST: f32 = 0.42;
// A ship's waterline: how high its dark band reaches above the water and how dark it is, and
// how high rust streaks run up the hull from it, their color in linear light and strength.
const WATERLINE_BAND: f32 = 0.9;
const WATERLINE_DARK: f32 = 0.5;
const RUST_REACH: f32 = 5.0;
const RUST_COLOR: vec3<f32> = vec3<f32>(0.20, 0.08, 0.03);
const RUST_MOST: f32 = 0.4;
// Paint worn off exposed faces close up, to the metal beneath, in linear light.
const CHIP_NEAR: f32 = 220.0;
const CHIP_METAL: vec3<f32> = vec3<f32>(0.11, 0.11, 0.115);

// Hull numbers: dark stencilled paint, a digit's half width and half height and its strokes'
// half width, in plates, the gap between the two digits' middles, and how far off they are drawn.
const NUMBER_PAINT: vec3<f32> = vec3<f32>(0.035, 0.038, 0.042);
const DIGIT_HALF: vec2<f32> = vec2<f32>(0.075, 0.14);
const DIGIT_STROKE: f32 = 0.018;
const DIGIT_GAP: f32 = 0.22;
const MARK_FAR: f32 = 600.0;
const SHIP_NUMBER_SCALE: f32 = 2.5;
// Which of a seven-segment digit's strokes are lit, for 0 to 9: top, upper right, lower right,
// bottom, lower left, upper left, middle, from the lowest bit.
const DIGIT_STROKES: array<u32, 10> = array<u32, 10>(0x3fu, 0x06u, 0x5bu, 0x4fu, 0x66u, 0x6du, 0x7du, 0x07u, 0x7fu, 0x6fu);

// How far `point` is from a stroke from `start` to `end`.
fn stroke_distance(point: vec2<f32>, start: vec2<f32>, end: vec2<f32>) -> f32 {
    let along = end - start;
    let share = clamp(dot(point - start, along) / dot(along, along), 0.0, 1.0);
    return length(point - start - along * share);
}

// How much of a point at `point` in plates from the middle of the plate it is painted in is
// covered by the two-digit hull `number`, reading forward, with edges softened by `blur`.
fn hull_number(point: vec2<f32>, number: u32, blur: f32) -> f32 {
    let box = vec2<f32>(DIGIT_GAP * 0.5 + DIGIT_HALF.x + DIGIT_STROKE, DIGIT_HALF.y + DIGIT_STROKE);
    if (any(abs(point) > box + vec2<f32>(blur))) {
        return 0.0;
    }
    let tens = point.x < 0.0;
    let digit = select(number % 10u, (number / 10u) % 10u, tens);
    var strokes = DIGIT_STROKES;
    let lit = strokes[digit];
    let at = point - vec2<f32>(select(DIGIT_GAP * 0.5, -DIGIT_GAP * 0.5, tens), 0.0);
    let w = DIGIT_HALF.x;
    let h = DIGIT_HALF.y;
    var nearest = 1.0;
    if ((lit & 1u) != 0u) { nearest = min(nearest, stroke_distance(at, vec2<f32>(-w, h), vec2<f32>(w, h))); }
    if ((lit & 2u) != 0u) { nearest = min(nearest, stroke_distance(at, vec2<f32>(w, h), vec2<f32>(w, 0.0))); }
    if ((lit & 4u) != 0u) { nearest = min(nearest, stroke_distance(at, vec2<f32>(w, 0.0), vec2<f32>(w, -h))); }
    if ((lit & 8u) != 0u) { nearest = min(nearest, stroke_distance(at, vec2<f32>(-w, -h), vec2<f32>(w, -h))); }
    if ((lit & 16u) != 0u) { nearest = min(nearest, stroke_distance(at, vec2<f32>(-w, 0.0), vec2<f32>(-w, -h))); }
    if ((lit & 32u) != 0u) { nearest = min(nearest, stroke_distance(at, vec2<f32>(-w, h), vec2<f32>(-w, 0.0))); }
    if ((lit & 64u) != 0u) { nearest = min(nearest, stroke_distance(at, vec2<f32>(-w, 0.0), vec2<f32>(w, 0.0))); }
    return 1.0 - smoothstep(DIGIT_STROKE, DIGIT_STROKE + blur, nearest);
}

// A unit scorches below this share of its health: blackened patches spreading over its paint
// as it is hurt worse, nearly all of it near death, in linear light.
const SCORCHED_BELOW: f32 = 0.6;
const CHARRED: vec3<f32> = vec3<f32>(0.018, 0.016, 0.015);

// Subtle wear on a painted part (meshes::Shape::wear): seams between armor plates with a bolt
// at each corner, dust and mud up the lower hull of land units, a dark band and rust streaks
// at ships' waterlines, and paint chipped from exposed faces close up. All of it is laid out
// on the shape itself, so it moves with the unit and needs no texture.
fn weathered(albedo: vec3<f32>, input: UnitOutput, kind: u32, plate_rate: vec3<f32>, distance: f32, up: f32) -> vec3<f32> {
    let wear = (input.material >> 8u) & 3u;
    if ((input.material & (LEAVES | BARE_STONE)) != 0u) {
        return grown(albedo, input, plate_rate, up);
    }
    if (wear == WEAR_NONE || !(kind == TRIM || kind == HULL || kind == PANEL)) {
        return albedo;
    }
    var color = albedo;
    let plates = input.body.xyz;
    let rise = input.body.w;
    // How much the face is a side rather than a top, for what runs down sides only.
    let side = 1.0 - smoothstep(0.5, 0.8, abs(up));
    // Plates lie across a top, and along and up a side, whichever way the side faces: along a
    // side facing right or left only the forward part changes, and along one facing forward or
    // back only the rightward part.
    let top = abs(up) > 0.7;
    let along = plates.x + plates.y;
    let plane = select(vec2<f32>(along, plates.z), plates.xy, top);
    let survey = (input.material & SURVEY) != 0u;
    if (distance < WEAR_FAR && !survey) {
        let rate = select(max(plate_rate.x + plate_rate.y, plate_rate.z), max(plate_rate.x, plate_rate.y), top);
        let cell = fract(plane / PLATE + 0.5);
        let in_from = min(cell, vec2<f32>(1.0) - cell) * PLATE;
        let blur = max(rate, 0.0005);
        // A seam narrower than a pixel is drawn a pixel wide and as much fainter, so that the
        // plates still show at play distance without shimmering, and goes once plates are only
        // a few pixels across. Bolts go once they are under a pixel.
        let width = max(SEAM_WIDTH, blur * 0.75);
        let shown = (SEAM_WIDTH / width) * (1.0 - smoothstep(PLATE.y * 0.12, PLATE.y * 0.25, blur));
        if (shown > 0.0) {
            let seam = 1.0 - smoothstep(width, width + blur, min(in_from.x, in_from.y));
            let bolt = (1.0 - smoothstep(BOLT_RADIUS, BOLT_RADIUS + blur, length(in_from - vec2<f32>(BOLT_INSET)))) * (1.0 - smoothstep(BOLT_RADIUS, BOLT_RADIUS * 3.0, blur));
            color = color * mix(1.0, SEAM_SHADE, seam * shown) * mix(1.0, BOLT_SHADE, bolt);
            // Each plate a shade lighter or darker than the next, and here and there one is a
            // louvred vent: dark slots across its middle.
            let which = hash_u32(bitcast<u32>(i32(floor(plane.x / PLATE.x + 0.5))) * 1973u + bitcast<u32>(i32(floor(plane.y / PLATE.y + 0.5))) * 9277u + select(0u, 26699u, top));
            let plate_shown = 1.0 - smoothstep(PLATE.y * 0.25, PLATE.y * 0.5, blur);
            color = color * (1.0 + (f32(which & 255u) / 255.0 - 0.5) * PLATE_VARIES * plate_shown);
            if (kind != TRIM && ((which >> 8u) & 7u) == 0u) {
                let slot = abs(fract(cell.y * VENT_SLOTS) - 0.5) * 2.0;
                let slot_blur = min(blur / PLATE.y * VENT_SLOTS * 2.0, 1.0);
                let within = step(0.2, min(cell.x, 1.0 - cell.x)) * step(0.16, min(cell.y, 1.0 - cell.y));
                color = color * mix(1.0, VENT_SHADE, within * smoothstep(0.45 - slot_blur, 0.45 + slot_blur, slot) * plate_shown);
            }
        }
        let number = (input.material >> 15u) & 0x7fu;
        // A ship's number, on plates far larger than a vehicle's, is painted larger for its size.
        let scale = select(1.0, SHIP_NUMBER_SCALE, wear == WEAR_SEA);
        let stroke_rate = rate / scale;
        if (number > 0u && distance < MARK_FAR && up > 0.8 && stroke_rate < DIGIT_STROKE * 4.0) {
            let row = f32(i32((input.material >> 10u) & 31u) - 16);
            let painted = hull_number(vec2<f32>(plane.x, plane.y - row * PLATE.y) / scale, number, max(stroke_rate, 0.0005));
            // Gone once its strokes are too thin to read, rather than a smudge.
            color = mix(color, NUMBER_PAINT, painted * (1.0 - smoothstep(DIGIT_STROKE * 1.5, DIGIT_STROKE * 4.0, stroke_rate)));
        }
        if (distance < CHIP_NEAR && high_quality() && wear != WEAR_SEAMS) {
            // Only on the open faces that knocks reach, not in crowded corners.
            let chips = smoothstep(0.9, 0.95, value_noise(plane * 6.0 + vec2<f32>(along * 2.0, rise * 9.0)));
            color = mix(color, CHIP_METAL, chips * smoothstep(0.9, 1.0, input.openness) * 0.45);
        }
    }
    let hurt = f32((input.material >> 22u) & 15u) / 15.0;
    if (hurt > 0.0) {
        // Patches of soot that grow and join as the unit is hurt worse, darkest at their hearts.
        let soot = value_noise(plane * 0.8 + vec2<f32>(rise * 1.6, along * 0.3));
        let reach = hurt * 0.75;
        let scorched = 1.0 - smoothstep(reach - 0.12, reach + 0.04, soot);
        color = mix(color * (1.0 - 0.25 * hurt), CHARRED, scorched * 0.85);
    }
    if (wear == WEAR_GROUND && side > 0.0 && rise < GRIME_HEIGHT * 1.2) {
        // Thickest at the foot and thinning upwards in uneven streaks, splashed higher here and there.
        let streaks = value_noise(vec2<f32>(along * 2.0, rise * 5.0));
        let grime = (1.0 - smoothstep(0.0, GRIME_HEIGHT * (0.6 + 0.6 * streaks), rise)) * (0.55 + 0.45 * streaks);
        // Sealed ceramic sheds most of it.
        color = mix(color, climate.dirt.rgb * 0.75, grime * side * GRIME_MOST * select(1.0, 0.45, survey));
    } else if (wear == WEAR_SEA && side > 0.0) {
        let above = input.relative.z + globals.terrain_origin.z - globals.terrain_scale.w;
        if (above > RUST_REACH) {
            return color;
        }
        let band = 1.0 - smoothstep(WATERLINE_BAND * 0.5, WATERLINE_BAND, above);
        // Streaks run straight down the hull: noise across it only, stretched up it.
        let streak = smoothstep(0.62, 0.85, value_noise(vec2<f32>(along * 3.0, above * 0.12)));
        let rust = streak * (1.0 - smoothstep(0.0, RUST_REACH, above)) * side;
        color = mix(color, RUST_COLOR, rust * RUST_MOST);
        color = color * mix(1.0, WATERLINE_DARK, band * side);
    }
    return color;
}

// Leaves in clumps, dark between them, or stone in weathered blocks, laid on the shape itself.
fn grown(albedo: vec3<f32>, input: UnitOutput, plate_rate: vec3<f32>, up: f32) -> vec3<f32> {
    let at = input.body.xyz;
    let plane = select(vec2<f32>(at.x + at.y, at.z), at.xy, abs(up) > 0.7);
    let rate = max(plate_rate.x, max(plate_rate.y, plate_rate.z));
    if ((input.material & LEAVES) != 0u) {
        let shown = 1.0 - smoothstep(0.1, 0.3, rate);
        if (shown <= 0.0) {
            return albedo;
        }
        let clumps = value_noise(plane * 3.1 + at.z) * 0.6 + value_noise(plane * 8.3 - at.z * 2.0) * 0.4;
        return albedo * mix(1.0, 0.35 + 1.3 * clumps, shown);
    }
    let level = log2(max(rate * STONE_SCALE * 512.0, 1.0));
    let blocks = textureSampleLevel(pattern_texture, wave_sampler, plane * STONE_SCALE, level).b - 0.5;
    return albedo * (1.0 + blocks * 1.8);
}
// How much of the rock pattern a plate's width of a stone spans.
const STONE_SCALE: f32 = 0.16;

@fragment
fn fs_unit(input: UnitOutput) -> @location(0) vec4<f32> {
    // Worked out before any branch, as screen-space rates of change must be.
    let tread_width = fwidth(input.tread.x);
    let plate_rate = fwidth(input.body.xyz);
    let rise_rate = fwidth(input.body.w);
    let across = dpdx(input.relative);
    let down = dpdy(input.relative);
    let edge_across = dpdx(input.edge);
    let edge_down = dpdy(input.edge);
    let curved = length(fwidth(input.normal)) / max(length(across) + length(down), 0.00001);
    let kind = input.material & MATERIAL_MASK;
    if (kind == GLOW || input.morph >= 1.0) {
        // With bloom on, glowing parts shine past white and glow, until they turn into dots.
        if (input.morph >= 1.0) {
            return vec4<f32>(on_screen(input.albedo), 1.0);
        }
        let gain = select(1.0, mix(globals.post.y, 1.0, input.morph), globals.post.x > 0.5);
        // Brightest at its heart and dimmer towards its rim, as a lamp behind glass is.
        let out_from_middle = max(abs(input.edge.x), abs(input.edge.y));
        var lamp = input.albedo * (1.08 - LAMP_RIM * out_from_middle * out_from_middle);
        if (curved > ORB_CURVE) {
            // A round one is a ball of light: white at its heart, deepening to its own color and
            // then into shade round its rim, so that it is a ball and not a disc.
            let facing = clamp(dot(normalize(input.normal), normalize(-input.relative)), 0.0, 1.0);
            let deep = input.albedo * input.albedo;
            lamp = mix(deep * 0.35, input.albedo * 0.9, smoothstep(0.1, 0.75, facing));
            lamp = lamp + vec3<f32>(0.45) * smoothstep(0.72, 1.0, facing);
        }
        return vec4<f32>(lamp * gain, 1.0);
    }
    let flat_normal = normalize(input.normal);
    let to_eye = normalize(-input.relative);
    let distance = length(input.relative);
    let survey = (input.material & SURVEY) != 0u;
    // The face's hard edges, rounded off to catch the light, and how far in from them the point is.
    var rounding = Rounding(flat_normal, 0.0, 1.0e6, 0.0, 1.0);
    if (distance < select(BEVEL_FAR * 0.5, BEVEL_FAR, high_quality())) {
        rounding = rounded_edges(input.edge, edge_across, edge_down, across, down, flat_normal);
    }
    let normal = rounding.normal;
    // Faces turned from the sun need not look up whether anything shadows them.
    var sun = max(dot(normal, LIGHT), 0.0) * input.land.x;
    if (sun > 0.0) {
        sun = sun * sun_reaches(input.relative, flat_normal);
    }
    // Low on its sides a unit or building sees more ground than sky, and stands in its own shade: darker
    // from its middle down to its foot, so that it looks heavy and planted.
    let planted = 1.0 - FOOT_SHADE * (1.0 - smoothstep(0.0, FOOT_REACH, input.body.w)) * (1.0 - max(flat_normal.z, 0.0) * 0.6);
    let ambient = mix(climate.ground_bounce.rgb, climate.sky.rgb, normal.z * 0.5 + 0.5) * input.land.y * UNIT_FILL * planted;
    // Crowded corners lose most of the sky's light and some of the sun's, which sets parts
    // apart where they meet, as a stylized contact shadow.
    let open = input.openness;
    // Gaps between track links, faded to their mean where they would shimmer.
    var albedo = input.albedo;
    if (input.tread.y > 0.5) {
        let along = fract(input.tread.x);
        let edge = max(tread_width, 0.02);
        let link = smoothstep(0.0, edge, along) * (1.0 - smoothstep(0.62 - edge, 0.62, along));
        let shade = mix(TREAD_GAP_SHADE, 1.0, link);
        let mean = mix(TREAD_GAP_SHADE, 1.0, 0.62);
        albedo = albedo * mix(shade, mean, smoothstep(TREAD_FADE.x, TREAD_FADE.y, tread_width));
    } else {
        if (kind == TRIM && !survey) {
            // A wide painted panel sits in a dark metal frame, rather than being a flat slab of
            // the team's color to its very edge.
            let frame = min(rounding.half_width * FRAME_SHARE, FRAME_MOST);
            let framed = (1.0 - smoothstep(frame - rounding.pixel, frame, rounding.inside)) * smoothstep(FRAME_FROM, FRAME_FROM * 1.6, rounding.half_width);
            albedo = mix(albedo, FRAME_METAL, framed);
        }
        if (kind == HULL && (input.material & (GARRISON | BREAKERS)) != 0u) {
            let above = smoothstep(0.3, 0.65, flat_normal.z);
            let garrison = (input.material & GARRISON) != 0u;
            albedo = mix(select(BREAKERS_SIDE, GARRISON_SIDE, garrison), select(BREAKERS_TOP, GARRISON_TOP, garrison), above);
        }
        albedo = weathered(albedo, input, kind, plate_rate, distance, flat_normal.z);
    }

    // What it is made of: how rough, and how much light it reflects straight on, in what color.
    var roughness = 0.42;
    var mirror = vec3<f32>(0.05);
    var emitted = vec3<f32>(0.0);
    if (kind == METAL) {
        roughness = 0.3;
        mirror = METAL_MIRROR;
    } else if (kind == GLASS) {
        roughness = 0.12;
        mirror = vec3<f32>(0.22);
    } else if (survey) {
        // Glazed ceramic: a tighter, brighter highlight than matte paint.
        roughness = 0.24;
        mirror = select(vec3<f32>(0.05), SURVEY_GOLD * 0.8, kind == PANEL);
        if (kind == HULL) {
            // A thin line of light inset round the body's sides.
            let side = 1.0 - smoothstep(0.4, 0.7, abs(flat_normal.z));
            let blur = max(rise_rate, 0.0005);
            let line = 1.0 - smoothstep(SURVEY_LINE_HALF, SURVEY_LINE_HALF + blur, abs(input.body.w - SURVEY_LINE_RISE));
            let gain = select(1.0, globals.post.y, globals.post.x > 0.5);
            emitted = SURVEY_LINE_LIGHT * line * side * gain * (1.0 - input.morph);
        }
    } else if (kind == HULL || kind == PANEL) {
        // Bare armor: part metal, reflecting in its own color.
        roughness = 0.38;
        mirror = albedo * 0.35 + vec3<f32>(0.03);
    }
    // Knocks wear the paint off exposed edges first.
    let worn = rounding.amount * smoothstep(0.75, 0.95, open);
    if (!survey && kind != GLASS) {
        albedo = mix(albedo, albedo * 1.35 + EDGE_WEAR, worn * 0.6);
    }

    let sunlit = climate.sun.rgb * sun * mix(1.0, open, SUN_OCCLUSION) * (0.4 + 0.6 * planted);
    var lit = albedo * (ambient * open + sunlit + blast_light(input.relative, normal));
    // What it mirrors: more of it at a glancing angle, and the sky, the horizon or the ground by
    // which way it looks. And the sun, as a highlight as broad as the surface is rough.
    let facing = clamp(dot(normal, to_eye), 0.0, 1.0);
    let glance = 1.0 - facing;
    let glance2 = glance * glance;
    let fresnel = mirror + (vec3<f32>(1.0) - mirror) * (glance2 * glance2 * glance * (1.0 - roughness));
    let halfway = normalize(LIGHT + to_eye);
    let rough2 = roughness * roughness;
    let rough4 = rough2 * rough2;
    let peak = dot(normal, halfway);
    let spread = peak * peak * (rough4 - 1.0) + 1.0;
    let highlight = min(rough4 / (3.14159 * spread * spread) * 0.25, 2.0);
    lit = lit + fresnel * (surroundings(reflect(-to_eye, normal)) * input.land.y * open + sunlit * highlight);
    // Outlines catch a little more light from further out, where units are small and the ground
    // busy round them.
    let rim = glance2 * glance * mix(RIM_NEAR, RIM_FAR, smoothstep(RIM_NEAR_DISTANCE, RIM_FAR_DISTANCE, distance));
    lit = lit + rim * mix(input.albedo, vec3<f32>(1.0), 0.4) * open;
    if (survey && kind == GLASS && distance < WEAR_FAR) {
        // A phased array's grid of elements, faint dots on the black glass, gone before they shimmer.
        let cells = input.body.xyz * SURVEY_DOT_PITCH;
        let rate = max(max(plate_rate.x, plate_rate.y), plate_rate.z) * SURVEY_DOT_PITCH;
        let near = fract(cells + vec3<f32>(0.5)) - vec3<f32>(0.5);
        let dot_mask = 1.0 - smoothstep(0.18, 0.18 + rate, length(near));
        lit = lit + SURVEY_DOTS * dot_mask * (1.0 - smoothstep(0.15, 0.35, rate)) * input.land.y;
    }
    lit = lit + emitted;
    return vec4<f32>(mix(tone(hazed(lit, input.relative)), on_screen(input.albedo), input.morph), 1.0);
}

// How much more of the sky's light units get than the ground does, so that they read in shade.
const UNIT_FILL: f32 = 1.15;
// How much light the foot of a unit loses, and how far up its box that reaches.
const FOOT_SHADE: f32 = 0.62;
const FOOT_REACH: f32 = 0.55;
// How much dimmer a lamp is at its rim.
const LAMP_RIM: f32 = 0.55;
// How sharply a lamp's surface must curve, in radians a world unit, to be drawn as a ball.
const ORB_CURVE: f32 = 0.004;
// What bare metal reflects straight on, and the metal showing where paint is worn off an edge.
const METAL_MIRROR: vec3<f32> = vec3<f32>(0.30, 0.31, 0.33);
const EDGE_WEAR: vec3<f32> = vec3<f32>(0.10, 0.10, 0.105);
// The dark metal frame round a wide panel of team paint: its width as a share of half the
// panel's, at most, in world units, and how wide half a panel must be to have one.
const FRAME_SHARE: f32 = 0.2;
const FRAME_MOST: f32 = 0.9;
const FRAME_FROM: f32 = 1.6;
const FRAME_METAL: vec3<f32> = vec3<f32>(0.045, 0.048, 0.054);

// What a surface looking along `direction` mirrors: the sky overhead, the bright horizon, or the
// ground.
fn surroundings(direction: vec3<f32>) -> vec3<f32> {
    let low = mix(climate.ground_bounce.rgb * 0.6, climate.sky_horizon.rgb, smoothstep(-0.35, 0.12, direction.z));
    return mix(low, climate.sky_zenith.rgb, smoothstep(0.1, 0.8, direction.z));
}

// A hard edge is rounded off over this much of the face, in world units, and a pixel at least,
// turning the light this far, and is drawn at all within this distance (half of it on low quality).
const BEVEL_WIDTH: f32 = 0.28;
const BEVEL_TURN: f32 = 0.75;
const BEVEL_FAR: f32 = 900.0;

struct Rounding {
    // The face's normal, turned outwards near a hard edge.
    normal: vec3<f32>,
    // How far into the rounding the point is, from 0 to 1 on the edge itself.
    amount: f32,
    // How far in from the nearest hard edge the point is, and half the face's width between its
    // hard edges, the narrower way; far larger than any face if it has none.
    inside: f32,
    half_width: f32,
    // World units a pixel covers.
    pixel: f32,
};

// Rounds off a flat face's hard edges, as a real plate's are, from where the point is across the
// face (`edge`) and how that and its place change across and down the screen. It costs no
// triangles, and is what makes an edge a bright line on the side of the light.
fn rounded_edges(edge: vec2<f32>, edge_across: vec2<f32>, edge_down: vec2<f32>, across: vec3<f32>, down: vec3<f32>, normal: vec3<f32>) -> Rounding {
    // The directions along the face in which `edge` grows, by how much a world unit.
    let r1 = cross(down, normal);
    let r2 = cross(normal, across);
    let area = dot(across, r1);
    let over = select(1.0 / area, 0.0, abs(area) < 1.0e-9);
    let grow_u = (r1 * edge_across.x + r2 * edge_down.x) * over;
    let grow_v = (r1 * edge_across.y + r2 * edge_down.y) * over;
    let rate = max(vec2<f32>(length(grow_u), length(grow_v)), vec2<f32>(1.0e-6));
    let inside = (vec2<f32>(1.0) - abs(edge)) / rate;
    let half_width = vec2<f32>(1.0) / rate;
    let pixel = sqrt(abs(area));
    let width = max(BEVEL_WIDTH, pixel * 1.2);
    // Fainter as it is drawn wider than it is, and none on a face hardly wider than the rounding.
    let shown = min(BEVEL_WIDTH * 2.5 / width, 1.0) * smoothstep(vec2<f32>(width), vec2<f32>(width * 3.0), half_width);
    let amounts = (vec2<f32>(1.0) - smoothstep(vec2<f32>(0.0), vec2<f32>(width), inside)) * shown;
    let turned = normal + BEVEL_TURN * (grow_u / rate.x * sign(edge.x) * amounts.x + grow_v / rate.y * sign(edge.y) * amounts.y);
    return Rounding(normalize(turned), max(amounts.x, amounts.y), min(inside.x, inside.y), min(half_width.x, half_width.y), pixel);
}

// How high above the ground a unit is out of the hills' shadow: partly from the first height,
// fully from the second.
const UNIT_ALOFT_LOW: f32 = 8.0;
const UNIT_ALOFT_HIGH: f32 = 40.0;

// ---- The sun's shadow map ----

// A unit's shape as the sun sees it, for the shadow map: where it is, and nothing else.
// Dots, flashes and glowing parts cast nothing.
@vertex
fn vs_sun_depth(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(9) material: u32,
    @location(10) pivot: vec3<f32>,
    instance: InstanceInput,
) -> @builtin(position) vec4<f32> {
    let model = mat4x4<f32>(instance.m0, instance.m1, instance.m2, instance.m3);
    let center = instance.m3.xyz;
    let morph = dot_morph(instance, center, globals.view_proj * vec4<f32>(center, 1.0));
    let kind = material & MATERIAL_MASK;
    if (morph >= 1.0 || (material & FLASH) != 0u || kind == GLOW) {
        return vec4<f32>(0.0, 0.0, -1.0, 1.0);
    }
    var point = (model * vec4<f32>(animate(position, normal, material, pivot, instance).position, 1.0)).xyz;
    if ((material & SWAY) != 0u) {
        point = point + sway(position.z - pivot.z, center, length(instance.m2.xyz));
    }
    return globals.sun_view_proj * vec4<f32>(point, 1.0);
}

// How much sunlight reaches a camera-relative point on a unit facing `normal`, from 0 in the
// shadow of a unit (or another part of itself) to 1: four filtered taps of the shadow map,
// from a point pushed a little out along the normal so that faces do not shadow themselves.
// Beyond the map, and while it is not drawn, all of it.
fn sun_reaches(relative: vec3<f32>, normal: vec3<f32>) -> f32 {
    let texel = globals.sun_map.y;
    let lifted = relative + normal * texel * SUN_NORMAL_OFFSET;
    let mapped = globals.sun_view_proj * vec4<f32>(lifted, 1.0);
    let across = mapped.xy;
    let coordinates = vec2<f32>(across.x * 0.5 + 0.5, 0.5 - across.y * 0.5);
    let offset = vec2<f32>(0.5 / f32(textureDimensions(sun_depth).x));
    let depth = mapped.z - SUN_DEPTH_BIAS;
    var lit = textureSampleCompareLevel(sun_depth, sun_sampler, coordinates + vec2<f32>(-offset.x, -offset.y), depth);
    lit = lit + textureSampleCompareLevel(sun_depth, sun_sampler, coordinates + vec2<f32>(offset.x, -offset.y), depth);
    lit = lit + textureSampleCompareLevel(sun_depth, sun_sampler, coordinates + vec2<f32>(-offset.x, offset.y), depth);
    lit = lit + textureSampleCompareLevel(sun_depth, sun_sampler, coordinates + vec2<f32>(offset.x, offset.y), depth);
    let edge = max(abs(across.x), abs(across.y));
    let fade = smoothstep(globals.sun_map.z, 1.0, edge);
    let shown = select(0.0, 1.0, globals.sun_map.x > 0.5 && edge < 1.0 && mapped.z < 1.0);
    return mix(1.0, mix(lit * 0.25, 1.0, fade), shown);
}

// How far, in the shadow map's texels, a point is pushed out along its normal before it is
// looked up, and how much nearer the sun it counts as, in the map's depth.
const SUN_NORMAL_OFFSET: f32 = 1.5;
const SUN_DEPTH_BIAS: f32 = 0.0005;

// ---- Shadows ----

// How much of the light a shadow takes away, and how far above the ground it is drawn, so
// that it stays in front of the ground it lies on.
const SHADOW_DARKNESS: f32 = 1.0;
// What is left of the light in a shadow: the sky's, so shadows are cool.
const SHADOW_COLOR: vec3<f32> = vec3<f32>(0.27, 0.34, 0.47);
const SHADOW_LIFT: f32 = 0.4;
// An aircraft's shadow fades as it climbs, down to this share, at this height.
const HIGH_SHADOW: f32 = 0.55;
const HIGH_SHADOW_HEIGHT: f32 = 600.0;

fn terrain_sample(sample: vec2<i32>) -> f32 {
    let last = globals.terrain_grid.w - 1;
    let clamped = clamp(sample, vec2<i32>(0, 0), vec2<i32>(last, last));
    return f32(textureLoad(heights, clamped, 0).r) * globals.terrain_scale.x;
}

// The camera-relative height of the ground under a camera-relative point, on the same
// triangles the terrain grid draws, or of the water where that is higher.
fn ground_at(relative: vec2<f32>) -> f32 {
    let step = globals.terrain_grid.z;
    let grid = (relative - globals.terrain_origin.xy) / (globals.terrain_origin.w * f32(step));
    let cell = floor(grid);
    let along = grid - cell;
    let first = globals.terrain_grid.xy + vec2<i32>(cell) * step;
    let a = terrain_sample(first);
    let b = terrain_sample(first + vec2<i32>(step, 0));
    let c = terrain_sample(first + vec2<i32>(0, step));
    let d = terrain_sample(first + vec2<i32>(step, step));
    // Each grid square is two triangles, split from its (1, 0) corner to its (0, 1) corner.
    var height = d + (c - d) * (1.0 - along.x) + (b - d) * (1.0 - along.y);
    if (along.x + along.y <= 1.0) {
        height = a + (b - a) * along.x + (c - a) * along.y;
    }
    return max(height, globals.terrain_scale.w) - globals.terrain_origin.z;
}

// The same, on the ground as the terrain draws it this frame, coarser far away, for what is
// laid on it: shadows and scars.
fn drawn_ground_at(relative: vec2<f32>) -> f32 {
    let size = i32(globals.water.y);
    let grid = (relative - globals.terrain_origin.xy) / (globals.terrain_origin.w * f32(globals.terrain_grid.z));
    let cell = clamp(vec2<i32>(floor(grid)), vec2<i32>(0, 0), vec2<i32>(size - 2, size - 2));
    let along = clamp(grid - vec2<f32>(cell), vec2<f32>(0.0), vec2<f32>(1.0));
    let b = drawn_height(cell + vec2<i32>(1, 0));
    let c = drawn_height(cell + vec2<i32>(0, 1));
    var height = 0.0;
    if (along.x + along.y <= 1.0) {
        let a = drawn_height(cell);
        height = a + (b - a) * along.x + (c - a) * along.y;
    } else {
        let d = drawn_height(cell + vec2<i32>(1, 1));
        height = d + (c - d) * (1.0 - along.x) + (b - d) * (1.0 - along.y);
    }
    return max(height, globals.terrain_scale.w) - globals.terrain_origin.z;
}

struct ShadowOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) darkness: f32,
};

// Below this depth of water, in world units, the seabed's shadows are not drawn: the water
// lets under a tenth of the light down and back up there.
const SHADOW_DEPTH: f32 = 12.0;

// A shape flattened onto the ground along the sunlight, so that its shadow has its outline.
@vertex
fn vs_shadow(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(9) material: u32,
    @location(10) pivot: vec3<f32>,
    instance: InstanceInput,
) -> ShadowOutput {
    let model = mat4x4<f32>(instance.m0, instance.m1, instance.m2, instance.m3);
    let center = instance.m3.xyz;
    var out: ShadowOutput;
    // Shadows fade with the shapes as they become dots, and nothing under water casts one.
    let morph = dot_morph(instance, center, globals.view_proj * vec4<f32>(center, 1.0));
    let water = globals.terrain_scale.w - globals.terrain_origin.z;
    if (morph >= 1.0 || center.z < water) {
        out.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0);
        out.darkness = 0.0;
        return out;
    }
    // Moving parts cast their shadows where they are, and a flash casts none.
    if ((material & FLASH) != 0u) {
        out.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0);
        out.darkness = 0.0;
        return out;
    }
    // Nor does anything over deep water: its shadow would fall on the seabed, which the water
    // hides, and a ship's many triangles darkening it one over another were a large part of a
    // fleet's cost.
    let ground = ground_at(center.xy);
    if (ground < water - SHADOW_DEPTH) {
        out.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0);
        out.darkness = 0.0;
        return out;
    }
    let point = (model * vec4<f32>(animate(position, normal, material, pivot, instance).position, 1.0)).xyz;
    let flat = point.xy - LIGHT.xy / LIGHT.z * max(point.z - ground, 0.0);
    out.clip = globals.view_proj * vec4<f32>(flat, drawn_ground_at(flat) + SHADOW_LIFT, 1.0);
    let height = clamp((center.z - ground) / HIGH_SHADOW_HEIGHT, 0.0, 1.0);
    out.darkness = SHADOW_DARKNESS * (1.0 - morph) * mix(1.0, HIGH_SHADOW, height);
    return out;
}

@fragment
fn fs_shadow(input: ShadowOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(mix(vec3<f32>(1.0), SHADOW_COLOR, input.darkness), 1.0);
}

// ---- Battle scars ----

struct ScarOutput {
    @builtin(position) clip: vec4<f32>,
    // Across the scar, from -1 to 1 either way.
    @location(0) across: vec2<f32>,
    // Mark kind (factory yard -1, scorch 0, crater 1, tracks 2, wake 3, slick 4, shock ring 5),
    // strength and variation.
    @location(1) @interpolate(flat) look: vec3<f32>,
    @location(2) fog_coordinates: vec2<f32>,
    // Where it is on the map.
    @location(3) world: vec2<f32>,
    // How wide and long it is, in world units.
    @location(4) @interpolate(flat) size: vec2<f32>,
};

// How dark fresh track marks are, as the share of the ground they cover.
const TRACK_DARKNESS: f32 = 0.42;
// Embers in fresh scorched ground.
const EMBERS: vec3<f32> = vec3<f32>(1.1, 0.26, 0.04);
const SCORCH: vec3<f32> = vec3<f32>(0.035, 0.03, 0.025);
const CRATER_BOWL: vec3<f32> = vec3<f32>(0.05, 0.04, 0.03);
const THROWN_EARTH: vec3<f32> = vec3<f32>(0.19, 0.15, 0.10);
const SCAR_LIFT: f32 = 0.25;
// How far towards the eye a scorch mark, crater or shock ring is judged to lie, as a share of its
// size: hills finer than its squares, under a strategic missile's most of all, would stand
// through it.
const SCAR_PULL: f32 = 0.06;

// A flat square laid over the ground, bending with it, a little above it.
@vertex
fn vs_scar(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    instance: InstanceInput,
) -> ScarOutput {
    let model = mat4x4<f32>(instance.m0, instance.m1, instance.m2, instance.m3);
    let flat = (model * vec4<f32>(position, 1.0)).xy;
    var out: ScarOutput;
    let height = drawn_ground_at(flat);
    let place = vec3<f32>(flat, height + SCAR_LIFT);
    out.clip = globals.view_proj * vec4<f32>(place, 1.0);
    out.across = position.xy * 2.0;
    out.look = instance.color.rgb;
    let kind = instance.color.r;
    let on_land = height + globals.terrain_origin.z > globals.terrain_scale.w + 0.01;
    if (on_land && ((kind > -0.5 && kind < 1.5) || kind > 4.5)) {
        // Only its depth moves, which with reversed Z and no far plane is this over the distance.
        let nearer = SCAR_PULL * length(instance.m0.xy) / max(length(place), 1.0);
        out.clip.z = out.clip.z / (1.0 - min(nearer, 0.5));
    }
    let sample = (flat - globals.terrain_origin.xy) / globals.terrain_origin.w + vec2<f32>(globals.terrain_grid.xy);
    out.fog_coordinates = sample * globals.terrain_scale.z;
    out.world = world_from_relative(flat);
    out.size = vec2<f32>(length(instance.m0.xy), length(instance.m1.xy));
    return out;
}

// Dust, and how opaque the thickest of it is, in a ring running out from a big blast.
const RING_DUST: vec3<f32> = vec3<f32>(0.42, 0.35, 0.26);
const RING_OPACITY: f32 = 0.75;

// How opaque the ring of dust, or on the water of foam, round a big blast is: a sharp front with
// billows thinning out behind it. It widens as the effects draw it wider.
fn shock_ring(input: ScarOutput) -> f32 {
    let seed = input.look.z * 37.0;
    let reach = length(input.across);
    let direction = input.across / max(reach, 0.001);
    // Nearly round, with tongues of dust reaching a little ahead.
    let front = reach + (value_noise(direction * 5.0 + vec2<f32>(seed, -seed)) - 0.5) * 0.1;
    let billows = value_noise(input.across * 7.0 + vec2<f32>(-seed, seed));
    let trail = smoothstep(0.35 + 0.3 * billows, 0.86, front);
    return trail * (1.0 - smoothstep(0.88, 0.95, front)) * (0.6 + 0.4 * billows) * RING_OPACITY * input.look.y;
}

// The shade where something heavy meets the ground, which the sky's light hardly reaches: its color,
// and how far out, as a share of its square, it is still full.
const CONTACT_SHADE: vec3<f32> = vec3<f32>(0.012, 0.014, 0.018);
const CONTACT_FROM: f32 = 0.5;

@fragment
fn fs_scar(input: ScarOutput) -> @location(0) vec4<f32> {
    let sight = 0.18 + 0.82 * textureSample(fog_texture, fog_sampler, input.fog_coordinates).r;
    if (input.look.x < -0.5) {
        // In half-slab widths, the concrete edge is at 1. The two open ramps face east and west.
        let p = abs(input.across) * vec2<f32>(2.0, 1.4);
        let grain = value_noise(input.world * 0.22);
        let rough = (value_noise(input.world * 0.085) - 0.5) * 0.13;
        let contact = 1.0 - smoothstep(1.0, 1.18, max(p.x, p.y) + rough);
        let shoulder = 1.0 - smoothstep(1.05, 1.34, max(p.x, p.y) + rough);
        let lane = (1.0 - smoothstep(0.44, 0.68, p.y + rough))
                 * (1.0 - smoothstep(1.29, 1.91, p.x + rough));
        let wheel = (1.0 - smoothstep(0.045, 0.12, abs(p.y - 0.28) + rough * 0.3)) * lane;
        let soil = mix(climate.dirt.rgb, climate.dirt_damp.rgb, 0.3 + 0.5 * wheel);
        let weight = max(shoulder * 0.66, lane * 0.78) * input.look.y;
        let dry = 1.0 - smoothstep(-4.0, 0.0, shore_distance(input.world));
        return vec4<f32>(soil * (0.86 + 0.18 * grain - 0.37 * contact - 0.30 * wheel) * sight, weight * dry);
    }
    if (input.look.x > 5.5) {
        // The dark under and close about something standing on the ground, square with soft corners.
        let square = input.across * input.across;
        let reach = sqrt(sqrt(dot(square, square)));
        let under = 1.0 - smoothstep(CONTACT_FROM, 1.0, reach);
        return vec4<f32>(CONTACT_SHADE * sight, under * input.look.y);
    }
    if (input.look.x > 4.5) {
        let dry = 1.0 - smoothstep(-4.0, 0.0, shore_distance(input.world));
        return vec4<f32>(RING_DUST * sight, shock_ring(input) * dry);
    }
    // Wakes and slicks, the fourth and fifth kinds, are drawn over the water instead, by fs_wake.
    if (input.look.x > 2.5) {
        discard;
    }
    let seed = input.look.z * 37.0;
    // A ragged edge, never quite round.
    let ragged = (value_noise(input.across * 2.5 + vec2<f32>(seed, seed * 0.7)) - 0.5) * 0.3;
    let reach = length(input.across) + ragged;
    var color = SCORCH;
    var alpha = 0.0;
    if (input.look.x > 1.5) {
        // Track marks: two dark bands of churned earth along the way the vehicle went, faint
        // and broken a little, fading out at either end of the stretch so that stretches join.
        let side = abs(input.across.x);
        let band = smoothstep(0.32, 0.42, side) * (1.0 - smoothstep(0.72, 0.84, side));
        let along = 1.0 - smoothstep(0.45, 0.8, abs(input.across.y));
        let broken = 0.7 + 0.3 * value_noise(input.across * vec2<f32>(3.0, 9.0));
        return vec4<f32>(CRATER_BOWL * sight, band * along * broken * TRACK_DARKNESS * input.look.y);
    }
    if (input.look.x < 0.5) {
        // Blackened ground, solid in the middle and streaked outwards towards its edge.
        let direction = input.across / max(length(input.across), 0.001);
        let streaks = value_noise(direction * 2.2 + vec2<f32>(seed, -seed));
        let edge = smoothstep(0.2, 0.9, reach);
        alpha = (1.0 - smoothstep(0.45 + 0.35 * streaks, 1.0, reach)) * mix(0.8, 0.45 + 0.4 * streaks, edge);
        // Cracks of embers in the middle while it is fresh, going out one by one.
        let burning = input.look.x / 0.4;
        let vein = 1.0 - smoothstep(0.0, 0.03 + 0.03 * burning, abs(value_noise(input.world * 0.8 + vec2<f32>(seed, -seed)) - 0.5));
        let alight = smoothstep(1.15 - 0.7 * burning, 1.35 - 0.7 * burning, value_noise(input.world * 0.3 - vec2<f32>(seed, seed)));
        color += EMBERS * vein * alight * burning * (1.0 - smoothstep(0.35, 0.8, reach));
    } else {
        // A dark bowl ringed with lighter earth thrown up out of it, and dark spatter beyond.
        let bowl = 1.0 - smoothstep(0.3, 0.5, reach);
        let rim = smoothstep(0.4, 0.54, reach) * (1.0 - smoothstep(0.58, 0.74, reach));
        let spatter = (1.0 - smoothstep(0.7, 1.0, reach)) * 0.25;
        color = mix(CRATER_BOWL, THROWN_EARTH, rim / max(bowl + rim, 0.001));
        alpha = max(bowl * 0.72, max(rim * 0.4, spatter));
    }
    return vec4<f32>(color * sight, alpha * input.look.y);
}

// How wide each arm of foam in a ship's wake is when new, in world units, and how much wider
// the wake gets for each unit behind the ship, as the effects set it (`WAKE_SPREAD`).
const WAKE_ARM: f32 = 12.0;
const WAKE_SPREAD: f32 = 0.5;

// A ship's wake, laid flat on the water after it is drawn: two thin arms of foam along its
// edges, which open out into a V as the stretches behind the ship spread, and churned water
// down the middle that settles first. Its look is the fourth kind of scar, how strongly it
// shows, and how far through its life it is.
@fragment
fn fs_wake(input: ScarOutput) -> @location(0) vec4<f32> {
    let fog = textureSample(fog_texture, fog_sampler, input.fog_coordinates).r;
    if (input.look.x < 2.5) {
        discard;
    }
    if (input.look.x > 4.5) {
        let wet = smoothstep(-4.0, 0.0, shore_distance(input.world));
        let foam = FOAM_COLOR * mix(1.0, cloud_light(input.world), 0.5) * (0.18 + 0.82 * fog);
        return vec4<f32>(tone(strategic_sight(foam, fog, input.fog_coordinates)), shock_ring(input) * wet);
    }
    if (input.look.x > 3.5) {
        return oil_slick(input, fog);
    }
    let age = input.look.z;
    // Each stretch is drawn wider than the wake is where it lies, and narrows towards the ship,
    // as the wake does, so that the edges of one stretch meet those of the next in a straight
    // line instead of a step.
    let ahead = input.across.y * 0.5 * input.size.y;
    let width = input.size.x - WAKE_SPREAD * (0.5 * input.size.y + ahead);
    let side = abs(input.across.x) * input.size.x / max(width, 0.001);
    // The arms are foam a few units wide along either edge, however far the wake has spread,
    // widening a little as they break up.
    let from_edge = (1.0 - side) * width * 0.5;
    let arm = WAKE_ARM * (1.0 + age);
    let arms = smoothstep(0.0, arm * 0.25, from_edge) * (1.0 - smoothstep(arm * 0.35, arm, from_edge));
    let middle = (1.0 - smoothstep(0.1, 0.4, side)) * (1.0 - smoothstep(0.0, 0.12, age));
    // Stretches overlap and fade at either end, so that they join into one trail.
    let along = 1.0 - smoothstep(0.5, 1.0, abs(input.across.y));
    let broken = smoothstep(0.25, 0.75, value_noise(input.world / 7.0 + vec2<f32>(age * 6.0, 0.0)) * 0.7 + value_noise(input.world / 2.5) * 0.3);
    let alpha = (arms * 0.65 * (1.0 - age * 0.6) + middle * 0.55) * mix(0.35, 1.0, broken) * along * input.look.y;
    let sight = 0.18 + 0.82 * fog;
    let lit = FOAM_COLOR * mix(1.0, cloud_light(input.world), 0.5) * sight;
    return vec4<f32>(tone(strategic_sight(lit, fog, input.fog_coordinates)), alpha);
}

// How dark an oil slick is, and the colors of the bands where it thins out at its edge.
const OIL: vec3<f32> = vec3<f32>(0.018, 0.02, 0.024);
const FLOTSAM: vec3<f32> = vec3<f32>(0.2, 0.17, 0.13);

// A slick of oil on the water over a wreck on the sea floor, the fifth kind of scar: a dark,
// glossy film, ragged at its edge and slowly changing shape, with faint bands of color where it
// thins out, and scraps of debris afloat in it. Its look is how strongly it shows and a number
// that varies its shape. It marks where a wreck lies, as the water hides the floor.
fn oil_slick(input: ScarOutput, fog: f32) -> vec4<f32> {
    let time = globals.water.x;
    let seed = input.look.z * 37.0;
    let drift = vec2<f32>(time * 0.013, -time * 0.009);
    let ragged = (value_noise(input.across * 1.7 + vec2<f32>(seed, -seed) + drift) - 0.5) * 0.5
        + (value_noise(input.across * 4.3 - vec2<f32>(seed, seed) - drift * 2.0) - 0.5) * 0.18;
    let reach = length(input.across) + ragged;
    let film = 1.0 - smoothstep(0.5, 0.95, reach);
    // Bands of color where the film thins, towards its edge.
    let thickness = reach * 7.0 + value_noise(input.world / 6.0 + drift * 4.0) * 3.0 + time * 0.05;
    let bands = 0.5 + 0.5 * cos(vec3<f32>(thickness) + vec3<f32>(0.0, 2.1, 4.2));
    let thin = smoothstep(0.3, 0.85, reach);
    var color = mix(OIL, bands * 0.28 + OIL, thin * 0.7);
    // Scraps of debris afloat in the middle of it.
    let scraps = step(0.86, value_noise(input.world / 1.4 + vec2<f32>(seed * 3.0))) * (1.0 - smoothstep(0.25, 0.6, reach));
    color = mix(color, FLOTSAM, scraps);
    let alpha = max(film * mix(0.62, 0.3, thin), scraps * 0.85) * input.look.y;
    let sight = 0.18 + 0.82 * fog;
    let lit = color * mix(1.0, cloud_light(input.world), 0.5) * sight;
    return vec4<f32>(tone(strategic_sight(lit, fog, input.fog_coordinates)), alpha);
}

// ---- Smoke ----

struct SmokeOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) albedo: vec3<f32>,
    @location(2) opacity: f32,
    @location(3) relative: vec3<f32>,
    // Where to look its billows up in the field texture.
    @location(4) billows: vec2<f32>,
};

// How much of the field texture one puff spans, and how far smoke and fire wear away at the edge
// where the billows are thin.
const BILLOWS: f32 = 0.42;
const SMOKE_RAGGED: f32 = 1.0;
const FIRE_RAGGED: f32 = 1.1;

// Lit softly like the units, and see-through by how opaque the puff is, which the hull
// color's last byte carries.
@vertex
fn vs_smoke(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    instance: InstanceInput,
) -> SmokeOutput {
    let model = mat4x4<f32>(instance.m0, instance.m1, instance.m2, instance.m3);
    var out: SmokeOutput;
    let relative = (model * vec4<f32>(position, 1.0)).xyz;
    out.clip = globals.view_proj * vec4<f32>(relative, 1.0);
    out.normal = (model * vec4<f32>(normal, 0.0)).xyz;
    out.albedo = to_linear(instance.color.rgb);
    out.opacity = instance.hull.a;
    out.relative = relative;
    // Laid over it from above and wrapped down its sides, from a different place for each puff
    // (effects.rs), so that no two billow alike.
    out.billows = (position.xy + position.z * vec2<f32>(0.6, -0.45)) * BILLOWS + vec2<f32>(instance.hull.r, instance.hull.g * 3.7);
    return out;
}

// Smoke billows: the field's patches make lumps on each puff that catch the sun or lie in their
// own shade, and eat into its edges, so that puffs together read as one rolling cloud.
@fragment
fn fs_smoke(input: SmokeOutput) -> @location(0) vec4<f32> {
    let lumps = textureSample(field_texture, wave_sampler, input.billows);
    let round = normalize(input.normal);
    let normal = normalize(round + vec3<f32>(lumps.r - 0.5, lumps.b - 0.5, 0.0) * 1.3);
    let ambient = mix(climate.ground_bounce.rgb, climate.sky.rgb, normal.z * 0.5 + 0.5);
    let folds = 0.62 + 0.6 * lumps.g;
    let lit = input.albedo * folds * (ambient + climate.sun.rgb * 0.95 * clamp(dot(normal, LIGHT) * 0.75 + 0.25, 0.0, 1.0));
    // Thinner towards its edges, as a cloud is, so that its facets do not show.
    let facing = abs(dot(round, normalize(-input.relative)));
    let thick = smoothstep(0.05, 0.6, facing - (1.0 - lumps.g) * (1.0 - facing) * SMOKE_RAGGED);
    return vec4<f32>(lit, input.opacity * thick);
}

// Fire (`Shape::Fireball`): the puff's color, which cools from white to orange to red over its
// life, white-hot where the ball faces the eye and through its color to a deep smoky red at its
// rim. Its billows are hotter and cooler in patches that churn, with soot between them as it
// cools, and break its edge into tongues of flame. Glows past white with bloom on.
const FIRE_CORE: f32 = 2.2;
const FIRE_RIM: vec3<f32> = vec3<f32>(0.62, 0.20, 0.06);
// A faction whose rounds burn cold, blue-white or pink (docs/faction-design.md), has more blue in its
// fire than green, which a powder fire never has: its rim is a deeper shade of its own color
// rather than red, and it leaves no soot.
const COLD_RIM: f32 = 0.55;
const COLD_CORE: f32 = 0.22;
const SOOT: vec3<f32> = vec3<f32>(0.035, 0.022, 0.018);
@fragment
fn fs_fire(input: SmokeOutput) -> @location(0) vec4<f32> {
    let drift = globals.water.x * 0.05;
    let first = textureSample(field_texture, wave_sampler, input.billows + vec2<f32>(drift, -drift * 0.7));
    let second = textureSample(field_texture, wave_sampler, input.billows * 1.9 - vec2<f32>(drift * 0.8, drift));
    let churn = first.r * 0.6 + second.g * 0.4;
    let facing = abs(dot(normalize(input.normal), normalize(-input.relative)));
    let heat = clamp(facing * facing * 0.9 + (churn - 0.5) * 1.1, 0.0, 1.0);
    // The color's green falls as it cools: how far from white-hot it is.
    let cooled = 1.0 - smoothstep(0.03, 0.45, input.albedo.g);
    let cold = smoothstep(0.0, 0.06, input.albedo.b - input.albedo.g);
    let core = input.albedo * FIRE_CORE + mix(vec3<f32>(0.25, 0.18, 0.08), vec3<f32>(COLD_CORE), cold) * heat;
    var color = mix(input.albedo * mix(FIRE_RIM, input.albedo * COLD_RIM, cold), input.albedo, smoothstep(0.0, 0.5, heat));
    color = mix(color, core, smoothstep(0.5, 0.95, heat));
    color = mix(color, SOOT, cooled * (1.0 - smoothstep(0.1, 0.5, heat)) * 0.85 * (1.0 - cold));
    let gain = select(1.0, globals.post.y, globals.post.x > 0.5);
    let solid = smoothstep(0.05, 0.45, facing - (1.0 - churn) * (1.0 - facing) * FIRE_RAGGED);
    return vec4<f32>(color * gain, solid);
}

// Light from fire, shots and sparks (meshes.rs, `Shape::Flare`), added onto what is behind it:
// brightest where the ball faces the eye, fading to nothing at its rim, so that it reads as a
// soft glow rather than a ball, and glows run together where they overlap. How bright it is,
// from 0 to 1, comes in the hull color's last byte; with bloom on it shines past white.
const FLARE_GAIN: f32 = 1.6;
@fragment
fn fs_flare(input: SmokeOutput) -> @location(0) vec4<f32> {
    let facing = abs(dot(normalize(input.normal), normalize(-input.relative)));
    let glow = facing * facing * facing;
    let gain = select(1.0, globals.post.y, globals.post.x > 0.5);
    return vec4<f32>(input.albedo * (input.opacity * glow * FLARE_GAIN * gain), 0.0);
}

// A bar of light (`Shape::Streak`), such as a laser's beam: a flat square laid along the instance's
// x, as long as that, and turned about it to face the eye, as wide as its y.
struct StreakOutput {
    @builtin(position) clip: vec4<f32>,
    // Along it from -1 at its tail to 1 at its head, and across it.
    @location(0) at: vec2<f32>,
    @location(1) albedo: vec3<f32>,
    // How bright it is, from 0 to 1, and whether it trails off towards its tail, as a shot's does,
    // or is as bright all along, as a beam is.
    @location(2) @interpolate(flat) look: vec2<f32>,
};

@vertex
fn vs_streak(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    instance: InstanceInput,
) -> StreakOutput {
    var out: StreakOutput;
    let middle = instance.m3.xyz + instance.m0.xyz * position.x;
    let across = cross(instance.m0.xyz, middle);
    let side = across / max(length(across), 0.0001) * length(instance.m1.xyz);
    out.clip = globals.view_proj * vec4<f32>(middle + side * position.y, 1.0);
    out.at = position.xy * 2.0;
    out.albedo = to_linear(instance.color.rgb);
    out.look = vec2<f32>(instance.hull.a, instance.hull.b);
    return out;
}

// How much of its width is white-hot, and how bright that and the glow about it are.
const STREAK_HEART: f32 = 0.2;
const STREAK_WHITE: f32 = 1.9;
const STREAK_GLOW: f32 = 1.5;
@fragment
fn fs_streak(input: StreakOutput) -> @location(0) vec4<f32> {
    let along = input.at.x * 0.5 + 0.5;
    // A shot's is a comet: full at its head, and thinning and dimming behind it.
    let tail = mix(1.0, along * along, input.look.y);
    let ends = smoothstep(0.0, 0.03, along) * (1.0 - smoothstep(0.96, 1.0, along));
    let out_from_middle = abs(input.at.y) / max(mix(1.0, 0.35 + 0.65 * along, input.look.y), 0.01);
    let soft = max(1.0 - out_from_middle, 0.0);
    let glow = soft * soft * soft;
    let heart = 1.0 - smoothstep(STREAK_HEART * 0.4, STREAK_HEART, out_from_middle);
    let gain = select(1.0, globals.post.y, globals.post.x > 0.5);
    let light = input.albedo * glow * STREAK_GLOW + mix(input.albedo, vec3<f32>(1.0), 0.72) * heart * STREAK_WHITE;
    return vec4<f32>(light * (tail * ends * input.look.x * gain), 0.0);
}

// ---- Shield domes ----

// A dome is a shell of light in its side's color, made of hexagonal plates: a bright rim, a
// bright line where it meets the ground or the water, and faint plates over its face, some
// glimmering, with a slow band of light climbing it. A strike sends a ring running out through
// the plates from where it hit, and a dome under heavy fire glows all over. As it wears down its
// plates go out. It rises plate by plate from the ground, and breaks up in a flash when it falls.
//
// What is happening to each comes with its instance (domes.rs). One that is not being struck,
// rising or falling skips the work for it, and one whose plates are too small on screen to see
// skips the plates, which is most of what a dome's pixels cost.

// How many plates fit from a dome's middle to its foot: more on a bigger one, so that size reads.
const DOME_PLATES_LEAST: f32 = 3.5;
const DOME_PLATES_MOST: f32 = 13.0;
const DOME_PLATES_PER_UNIT: f32 = 0.022;
const DOME_PLATES_BASE: f32 = 3.0;
// How brightly each part glows: the face, the wide soft edge and the thin hard rim, the plates'
// edges at rest, and the line along its foot.
const DOME_FACE: f32 = 0.055;
const DOME_EDGE: f32 = 0.34;
const DOME_RIM: f32 = 1.1;
const DOME_LINES: f32 = 0.17;
const DOME_FOOT: f32 = 0.7;
// A dome fades out as the camera comes close, from this many radii from its center to this many.
const DOME_FADE_FAR: f32 = 1.5;
const DOME_FADE_NEAR: f32 = 1.05;
// How far a dome's foot reaches down a slope to meet the ground, as a share of its radius.
const DOME_SKIRT: f32 = 0.35;
// How far a strike's ring runs, in world units, for the lightest and the heaviest.
const DOME_RING_LIGHT: f32 = 90.0;
const DOME_RING_HEAVY: f32 = 340.0;

struct DomeOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) color: vec4<f32>,
    // Where on the dome, as if it were a ball one unit in radius; it may be flattened.
    @location(1) ball: vec3<f32>,
    @location(2) relative: vec3<f32>,
    // The same, spread out flat with every part keeping its area, in plates.
    @location(3) plates: vec2<f32>,
    // How far it has faded as the camera comes close; its health, from 0 to 1; how far it has
    // risen, from 0 to 1, then fallen, from 1 to 2; and how hard it has been hit of late.
    @location(4) @interpolate(flat) state: vec4<f32>,
    // Its radius over its height, its radius, and whether any strike is running over it.
    @location(5) @interpolate(flat) size: vec3<f32>,
    // A number of its own, so that domes side by side do not shimmer in step.
    @location(6) @interpolate(flat) seed: u32,
    // Its latest strikes: where on the ball, and how hard; and how long ago, from 0 to 1.
    @location(7) @interpolate(flat) strike0: vec4<f32>,
    @location(8) @interpolate(flat) strike1: vec4<f32>,
    @location(9) @interpolate(flat) strike2: vec4<f32>,
    @location(10) @interpolate(flat) strike3: vec4<f32>,
    @location(11) @interpolate(flat) ages: vec4<f32>,
};

// A well-mixed number from another (the PCG hash).
fn hash_u32(value: u32) -> u32 {
    let state = value * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// A strike's place on the upper half of the ball, from its x and y, and how hard it is.
fn dome_strike(across: vec2<f32>, strength: f32) -> vec4<f32> {
    return vec4<f32>(across, sqrt(max(1.0 - dot(across, across), 0.0)), strength);
}

// Domes never shrink to dots, and their color's last component is how strongly they glow. A dome
// never turns, so the matrix's other places carry its strikes and its state instead (domes.rs,
// `dress`).
@vertex
fn vs_dome(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    instance: InstanceInput,
) -> DomeOutput {
    let radius = instance.m0.x * 0.5;
    let height = instance.m2.z;
    let standing = instance.m0.w;
    // The ball's center is on the ground, at the bottom of the shape's box.
    let center = instance.m3.xyz - vec3<f32>(0.0, 0.0, height * 0.5);
    let ball = vec3<f32>(position.xy * 2.0, position.z + 0.5);
    // It swells a little as it breaks.
    let swell = 1.0 + 0.05 * max(standing - 1.0, 0.0);
    var relative = center + ball * vec3<f32>(radius, radius, height) * swell;
    // Its lowest edge follows the ground down, so that no gap shows under it on a slope.
    if (ball.z < 0.001) {
        relative.z = clamp(ground_at(relative.xy) - 0.5, relative.z - radius * DOME_SKIRT, relative.z);
    }
    var out: DomeOutput;
    out.clip = globals.view_proj * vec4<f32>(relative, 1.0);
    // Faded away altogether, as every dome is that the camera is inside: folded up out of view, so
    // that its pixels, often the whole screen, cost nothing.
    let fade = smoothstep(DOME_FADE_NEAR, DOME_FADE_FAR, length(center) / max(radius, 0.001));
    if (fade <= 0.0) {
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
    out.color = instance.color;
    out.ball = ball;
    out.relative = relative;
    // Lambert's equal-area map of the ball, so that plates are as big at the foot as on top.
    let count = clamp(DOME_PLATES_BASE + radius * DOME_PLATES_PER_UNIT, DOME_PLATES_LEAST, DOME_PLATES_MOST);
    out.plates = ball.xy / sqrt(1.0 + ball.z) * count;
    // The hull color carries the dome's seed in its first three bytes and its health in its last.
    out.state = vec4<f32>(fade, instance.hull.a, standing, instance.m2.w);
    let bytes = vec3<u32>(round(instance.hull.rgb * 255.0));
    out.seed = bytes.x | (bytes.y << 8u) | (bytes.z << 16u);
    // (By hand: WebGL2 has no `unpack4x8unorm` in a vertex shader.)
    let strengths = vec4<f32>((vec4<u32>(instance.marks) >> vec4<u32>(0u, 8u, 16u, 24u)) & vec4<u32>(255u)) / 255.0;
    out.size = vec3<f32>(radius / max(height, 0.001), radius, f32(instance.marks != 0u));
    out.strike0 = dome_strike(instance.m1.xy, strengths.x);
    out.strike1 = dome_strike(instance.m1.zw, strengths.y);
    out.strike2 = dome_strike(instance.m0.yz, strengths.z);
    out.strike3 = dome_strike(instance.m2.xy, strengths.w);
    out.ages = instance.glow;
    return out;
}

// The hexagon a point is in, on a grid of them one unit across: how far the point is from its
// nearest edge, 0 on the edge and 0.5 in the middle, then the hexagon's middle.
fn hexagon_at(point: vec2<f32>) -> vec3<f32> {
    let repeat = vec2<f32>(1.0, 1.7320508);
    let half_repeat = repeat * 0.5;
    let first = point - repeat * floor(point / repeat) - half_repeat;
    let shifted = point - half_repeat;
    let second = shifted - repeat * floor(shifted / repeat) - half_repeat;
    let nearest = select(second, first, dot(first, first) < dot(second, second));
    let folded = abs(nearest);
    return vec3<f32>(0.5 - max(dot(folded, vec2<f32>(0.5, 0.8660254)), folded.x), point - nearest);
}

// How brightly one strike lights the dome at a point on the ball, `ragged` (from -0.5 to 0.5, by
// plate) breaking its ring up into plates: a ring running out and slowing, and a glow left
// behind it that dies away.
fn strike_light(ball: vec3<f32>, strike: vec4<f32>, age: f32, radius: f32, ragged: f32) -> f32 {
    let left = 1.0 - age;
    let reach = min(mix(DOME_RING_LIGHT, DOME_RING_HEAVY, strike.w) / radius, 1.8);
    let front = reach * (1.0 - left * left);
    let away = distance(ball, strike.xyz) + ragged * reach * 0.22;
    let ring = max(1.0 - abs(away - front) / (reach * 0.22), 0.0);
    let glow = max(1.0 - away / (reach * 0.55), 0.0);
    return (0.9 + 0.9 * strike.w) * left * (ring + 1.6 * glow * glow * left * left);
}

@fragment
fn fs_dome(input: DomeOutput) -> @location(0) vec4<f32> {
    let spread = fwidth(input.plates);
    let ball = normalize(input.ball);
    // The true surface's normal, flattened or not, so that the rim is smooth across the mesh's
    // flat faces.
    let normal = normalize(vec3<f32>(ball.xy, ball.z * input.size.x));
    let edge = 1.0 - abs(dot(normal, normalize(input.relative)));
    let edge2 = edge * edge;
    let health = input.state.y;
    let strain = input.state.w;
    let time = globals.water.x;

    // The plates, until they are only a few pixels across. `lines` is how much of a plate's edge
    // is here, `chance` a number from 0 to 1 of the plate's own, and `lit` whether it is working.
    let blur = length(spread);
    let near = 1.0 - smoothstep(0.12, 0.35, blur);
    var lines = 0.0;
    var chance = 0.5;
    var lit = 1.0;
    var glimmer = 0.0;
    if (near > 0.0) {
        let hexagon = hexagon_at(input.plates);
        let cell = vec2<i32>(round(hexagon.yz * vec2<f32>(2.0, 1.1547005)));
        chance = f32(hash_u32(input.seed ^ (u32(cell.x) * 73856093u) ^ (u32(cell.y) * 19349663u)) >> 8u) / 16777216.0;
        let line = 1.0 - smoothstep(0.0, max(blur * 1.3, 0.03), hexagon.x);
        let soft = max(1.0 - hexagon.x * 4.5, 0.0);
        lines = (line + 0.35 * soft * soft) * near;
        // Each plate glimmers now and then, on a cycle of its own.
        let wave = 0.5 + 0.5 * sin(time * (0.5 + chance) + chance * 97.0);
        glimmer = wave * wave * wave * wave * wave * near;
        // Worn down, more and more of them go out, the last ones flickering.
        let worn = (1.0 - health) * 0.75;
        lit = mix(1.0, smoothstep(worn - 0.04, worn + 0.04, fract(chance * 7.13) + 0.05 * sin(time * 9.0 + chance * 61.0)), near * step(0.01, worn));
    }
    let climb = max(sin(ball.z * 5.0 - time * 0.7 + f32(input.seed & 255u)), 0.0);
    let band = climb * climb * climb * climb;

    // What light runs over it: strikes, and the strain of being under fire.
    var struck = 0.0;
    if (input.size.z > 0.5) {
        let ragged = (chance - 0.5) * near;
        if (input.strike0.w > 0.0) { struck += strike_light(ball, input.strike0, input.ages.x, input.size.y, ragged); }
        if (input.strike1.w > 0.0) { struck += strike_light(ball, input.strike1, input.ages.y, input.size.y, ragged); }
        if (input.strike2.w > 0.0) { struck += strike_light(ball, input.strike2, input.ages.z, input.size.y, ragged); }
        if (input.strike3.w > 0.0) { struck += strike_light(ball, input.strike3, input.ages.w, input.size.y, ragged); }
    }

    // The line where it stands on the ground or the water, thick enough to see from afar.
    var foot = 0.0;
    if (ball.z < 0.3) {
        let ground = max(relief_at(world_from_relative(input.relative.xy), 0.0).w, globals.terrain_scale.w) - globals.terrain_origin.z;
        let above = max(input.relative.z - ground, 0.0);
        let thick = max(2.0 + input.size.y * 0.012, length(input.relative) * 0.004);
        let close = max(1.0 - above / thick, 0.0);
        let haze = max(1.0 - above / (thick * 6.0), 0.0);
        foot = close + 0.25 * haze * haze;
    }

    let rim = edge2 * edge2 * edge2;
    let plate = lines * (DOME_LINES + 0.10 * band + 0.30 * edge2 + 0.22 * glimmer + 0.35 * strain) + 0.07 * glimmer + 0.03 * chance * near;
    var glow = DOME_FACE + 0.02 * band + DOME_EDGE * edge2 + plate + 0.07 * strain;
    glow = glow * mix(0.35, 1.0, lit) + DOME_RIM * rim + DOME_FOOT * foot;
    glow = glow * input.color.a;
    // A strike lights the plates' edges most, and shows on plates that have gone out too.
    var hot = struck * (0.28 + 0.9 * lines);

    // Rising: plates come alight from the ground up, the newest brightest. Falling: a flash, and
    // then they go out one by one, all over.
    let standing = input.state.z;
    if (standing < 1.0) {
        let past = standing * 1.3 - ball.z - 0.2 * chance;
        glow = glow * step(0.0, past);
        hot = hot + 0.6 * step(0.0, past) * max(1.0 - past * 6.0, 0.0) * (0.3 + lines);
    } else if (standing > 1.0) {
        let gone = standing - 1.0;
        let left = step(gone * 1.1, chance + 0.1) * (1.0 - gone);
        glow = glow * left;
        hot = hot * left + left * (1.0 - gone) * (0.18 + 0.9 * lines);
    }

    // The hotter, the whiter. Mostly light added to what is behind it, hiding only a little.
    let fade = input.state.x;
    let light = (glow + hot) * fade;
    let white = min(0.06 + 0.7 * hot + 0.3 * rim, 0.72);
    let gain = select(1.0, 1.0 + 0.5 * min(hot + rim, 1.5), globals.post.x > 0.5);
    let color = mix(input.color.rgb, vec3<f32>(1.0), white) * light * gain;
    return vec4<f32>(color, min(light * 0.55, 0.6));
}

// ---- Terrain ----

struct TerrainOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) relative: vec3<f32>,
    // The ground's true height, for the colors that follow it: where the ground is drawn
    // coarser, its drawn height strays from it.
    @location(1) height: f32,
    @location(2) fog_coordinates: vec2<f32>,
    // Where it is on the map, for patterns that stay put as the camera moves.
    @location(3) world: vec2<f32>,
    // The ground's normal, then how far the ground around rises above it: above 0 in hollows
    // and creases, below 0 on ridges and crests (`surface_of`).
    @location(4) surface: vec4<f32>,
};

// A grid vertex of the terrain, for a grid index: which height sample it stands on, and where.
struct GridPoint {
    sample: vec2<i32>,
    offset: vec2<f32>,
};

fn grid_point(index: u32) -> GridPoint {
    // The grid's samples a side: the whole map's, up to its limit.
    let size = u32(globals.water.y);
    let grid = vec2<i32>(i32(index % size), i32(index / size));
    let first = globals.terrain_grid.xy;
    let last = globals.terrain_grid.w - 1;
    // Vertices beyond the map edge collapse onto it, so that the grid never leaves the map.
    let sample = clamp(first + grid * globals.terrain_grid.z, vec2<i32>(0, 0), vec2<i32>(last, last));
    return GridPoint(sample, vec2<f32>(sample - first) * globals.terrain_origin.w);
}

// ---- Level of detail (tiles.rs) ----

// Grid cells a side in a block, and the coarsest level: a vertex every 2^4 samples.
const BLOCK_CELLS: i32 = 16;
const MAX_LEVEL: f32 = 4.0;

// A level of detail with its steps held: whole levels hold for the first half of each step and
// blend to the next over the second. As `shaped_level` in tiles.rs.
fn shaped_level(raw: f32) -> f32 {
    if (raw <= 0.0) {
        return 0.0;
    }
    let whole = floor(raw);
    return min(whole + clamp((raw - whole) * 2.0 - 1.0, 0.0, 1.0), MAX_LEVEL);
}

// The height sample a grid vertex stands on.
fn grid_sample(grid: vec2<i32>) -> vec2<i32> {
    let last = globals.terrain_grid.w - 1;
    return clamp(globals.terrain_grid.xy + grid * globals.terrain_grid.z, vec2<i32>(0, 0), vec2<i32>(last, last));
}

// How coarse the ground is drawn at a grid vertex standing `height` high: 0 for every sample,
// rising by one each time the distance from the eye doubles past where the ground would stray
// from its true heights by `LOD_ERROR_PIXELS` on screen at the next level, and held down near
// the water's edge, so that the coast keeps its shape. As `plan_blocks` in tiles.rs.
fn vertex_level(grid: vec2<i32>, height: f32) -> f32 {
    if (globals.lod.x <= 0.0) {
        return 0.0;
    }
    let sample = grid_sample(grid);
    let relative = vec3<f32>(vec2<f32>(sample - globals.terrain_grid.xy) * globals.terrain_origin.w + globals.terrain_origin.xy, height - globals.terrain_origin.z);
    let blocks = f32(textureDimensions(stray_texture).x);
    let strays = textureSampleLevel(stray_texture, fog_sampler, vec2<f32>(grid) / (f32(BLOCK_CELLS) * blocks), 0.0).r;
    var raw = log2(max(length(relative), 0.001) / max(globals.lod.x * strays, 0.001));
    if (raw <= 0.0) {
        return 0.0;
    }
    if (globals.lod.w > 0.0) {
        let from_edge = abs(shore_distance(vec2<f32>(sample) * globals.terrain_origin.w));
        raw = min(raw, (from_edge - globals.lod.y) / globals.lod.z);
    }
    return shaped_level(raw);
}

// The height at a grid vertex of the ground drawn at `level`, a vertex every 2^level samples:
// on the coarser grid's triangles, split as the full grid's are, so that the finer cells laid
// on it match it.
fn level_height(grid: vec2<i32>, level: i32) -> f32 {
    if (level == 0) {
        return terrain_sample(grid_sample(grid));
    }
    let spacing = 1i << u32(level);
    let corner = (grid / spacing) * spacing;
    let along = vec2<f32>(grid - corner) / f32(spacing);
    let b = terrain_sample(grid_sample(corner + vec2<i32>(spacing, 0)));
    let c = terrain_sample(grid_sample(corner + vec2<i32>(0, spacing)));
    if (along.x + along.y <= 1.0) {
        let a = terrain_sample(grid_sample(corner));
        return a + (b - a) * along.x + (c - a) * along.y;
    }
    let d = terrain_sample(grid_sample(corner + vec2<i32>(spacing, spacing)));
    return d + (c - d) * (1.0 - along.x) + (b - d) * (1.0 - along.y);
}

// The ground at a grid vertex as its level of detail has it: its height, blended smoothly
// towards each coarser level's as the camera draws away, so that nothing pops when a block
// changes level, then the level. It depends only on where the vertex is, so every block that
// draws it agrees.
fn level_of_detail(grid: vec2<i32>) -> vec2<f32> {
    var height = terrain_sample(grid_sample(grid));
    let level = vertex_level(grid, height);
    if (level > 0.0) {
        let whole = i32(floor(level));
        let blend = level - f32(whole);
        height = level_height(grid, whole);
        if (blend > 0.0) {
            height = mix(height, level_height(grid, whole + 1), blend);
        }
    }
    return vec2<f32>(height, level);
}

fn block_level(block: vec2<i32>) -> i32 {
    return i32(textureLoad(block_levels, block, 0).r);
}

// The ground as the terrain draws it at a grid vertex: its height, then its level of detail.
// Along an edge between two blocks, the coarser block has fewer vertices: those the finer one
// has between them are laid on the straight line between its, so that no crack opens between
// the two.
fn drawn_vertex(grid: vec2<i32>) -> vec2<f32> {
    let on_edge = (grid % vec2<i32>(BLOCK_CELLS)) == vec2<i32>(0, 0);
    if (on_edge.x != on_edge.y) {
        // Across the edge, and along it.
        let across = select(1, 0, on_edge.x);
        let along = 1 - across;
        let blocks = textureDimensions(block_levels).x;
        var block = grid / BLOCK_CELLS;
        var level = 0;
        if (block[across] < i32(blocks)) {
            level = block_level(block);
        }
        block[across] = block[across] - 1;
        if (block[across] >= 0) {
            level = max(level, block_level(block));
        }
        let spacing = 1i << u32(level);
        let offset = grid[along] % spacing;
        if (offset != 0) {
            var first = grid;
            first[along] = grid[along] - offset;
            var second = first;
            second[along] = first[along] + spacing;
            return mix(level_of_detail(first), level_of_detail(second), f32(offset) / f32(spacing));
        }
    }
    return level_of_detail(grid);
}

fn drawn_height(grid: vec2<i32>) -> f32 {
    return drawn_vertex(grid).x;
}

// The ground's slopes, creases and height (relief.rs) at a point on the map, from the relief
// field's copy `level` sizes down.
fn relief_at(world: vec2<f32>, level: f32) -> vec4<f32> {
    return textureSampleLevel(relief_texture, fog_sampler, map_coordinates(world, textureDimensions(relief_texture).x), level);
}

// The ground's normal from a texel of the relief field, then its creases, for the light.
// Vertices pass the normal on, as they always have: blending normals across a triangle shades a
// cliff's foot and brow otherwise than blending slopes would.
fn surface_of(relief: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(normalize(vec3<f32>(-relief.xy, 1.0)), relief.z);
}

@vertex
fn vs_terrain(@builtin(vertex_index) index: u32) -> TerrainOutput {
    let point = grid_point(index);
    let size = u32(globals.water.y);
    let ground = drawn_vertex(vec2<i32>(i32(index % size), i32(index / size)));
    let relative = vec3<f32>(globals.terrain_origin.xy + point.offset, ground.x - globals.terrain_origin.z);
    var out: TerrainOutput;
    out.clip = globals.view_proj * vec4<f32>(relative, 1.0);
    out.relative = relative;
    out.height = terrain_sample(point.sample);
    out.fog_coordinates = vec2<f32>(point.sample) * globals.terrain_scale.z;
    out.world = vec2<f32>(point.sample) * globals.terrain_origin.w;
    // The field's texels lie on the samples, so this is the slope and creases at the sample.
    out.surface = surface_of(relief_at(out.world, 0.0));
    return out;
}

// Smooth noise from 0 to 1, changing over about one unit of `point`, from the noise tile in one
// fetch: the sample point is moved within
// its texel by the same easing, so that the filter's blend of the four corners is the eased
// one. Each layer of noise worked out from the hash cost four hashes, and a big screen's ground
// had over twenty layers a pixel, which was most of its cost.
fn value_noise(point: vec2<f32>) -> f32 {
    let cell = floor(point);
    let along = point - cell;
    let eased = along * along * (3.0 - 2.0 * along);
    return textureSampleLevel(noise_texture, wave_sampler, (cell + eased + vec2<f32>(0.5)) / NOISE_SIDE, 0.0).r;
}

// How strongly the sky and the sun light the ground, so that flat open ground in the sun is
// about as bright as it was before the sky had a color.
const GROUND_AMBIENT: f32 = 0.85;
const GROUND_SUN: f32 = 0.95;
// How much the wind's bands lighten and darken the grass.
const GRASS_WIND: f32 = 0.16;
// World units one copy of the close-up patterns spans.
const DETAIL_SIZE: f32 = 9.0;
// The same of the patterns from play height, on the ground and on a cliff's face, and of the
// kinds of ground.
const PATTERN_SIZE: f32 = 88.0;
const ROCK_SIZE: f32 = 78.0;
const FIELD_SIZE: f32 = 1700.0;
// Below where the most light that gets down to the seabed and back up, in any color, is this,
// the seabed is drawn plain (shade_terrain).
const DEEP_SEABED: f32 = 0.05;

// Where a point on the map is in a texture `side` texels a side whose first and last texels lie
// on the map's edges.
fn map_coordinates(world: vec2<f32>, side: u32) -> vec2<f32> {
    let map = f32(globals.terrain_grid.w - 1) * globals.terrain_origin.w;
    return (world / map * (f32(side) - 1.0) + 0.5) / f32(side);
}

// The land map (land.rs) at a point on the map: sunlight, openness, dampness.
fn land_at(world: vec2<f32>) -> vec3<f32> {
    let side = f32(textureDimensions(land_texture).x);
    let map = f32(globals.terrain_grid.w - 1) * globals.terrain_origin.w;
    let coordinates = (world / map * (side - 1.0) + 0.5) / side;
    return textureSampleLevel(land_texture, fog_sampler, coordinates, 0.0).rgb;
}

// Where a camera-relative point is on the map.
fn world_from_relative(relative: vec2<f32>) -> vec2<f32> {
    return relative - globals.terrain_origin.xy + vec2<f32>(globals.terrain_grid.xy) * globals.terrain_origin.w;
}

// The ground in blocks drawn at full detail, lit and colored from its vertices, which stand on
// every sample, so that it is just as the full grid draws it, even as they morph towards the
// next level's heights.
@fragment
fn fs_terrain(input: TerrainOutput) -> @location(0) vec4<f32> {
    return shade_terrain(input, input.surface, input.height);
}

// The ground in blocks drawn coarser (tiles.rs), whose vertices are too far apart to light and
// color it by: a cliff a cell wide would vanish between them. The light and the height for
// colors come from the relief field at each pixel instead, which does not change with the grid,
// so nothing pops when a block changes level. While its texels are over half a pixel across,
// it is laid on the full-detail grid's triangles, just as that grid's vertices would light it;
// beyond, it comes from the field's copy whose texels are about half a pixel across, so that it
// does not shimmer.
@fragment
fn fs_terrain_far(input: TerrainOutput) -> @location(0) vec4<f32> {
    // Across the screen's narrower footprint, so that ground seen at a slant stays sharp.
    let across = min(length(dpdx(input.world)), length(dpdy(input.world)));
    let level = log2(across / relief_spacing()) - 1.0;
    var ground: Ground;
    if (level <= 0.0) {
        ground = ground_on_grid(input.world);
    } else {
        let relief = relief_at(input.world, level);
        ground = Ground(surface_of(relief), relief.w);
        if (level < 1.0) {
            let grid = ground_on_grid(input.world);
            ground = Ground(mix(grid.surface, ground.surface, level), mix(grid.height, ground.height, level));
        }
    }
    return shade_terrain(input, ground.surface, ground.height);
}

// The ground for the light and colors: its normal and creases (`surface_of`), and its height.
struct Ground {
    surface: vec4<f32>,
    height: f32,
};

// World units between the relief field's texels.
fn relief_spacing() -> f32 {
    return f32(globals.terrain_grid.w - 1) * globals.terrain_origin.w / f32(textureDimensions(relief_texture).x - 1u);
}

// The ground at a point on the map as the full-detail grid draws it: from the relief field's
// texels at its triangle's corners, as the grid's vertices take them, across the triangle.
fn ground_on_grid(world: vec2<f32>) -> Ground {
    let last = i32(textureDimensions(relief_texture).x) - 2;
    let grid = world / relief_spacing();
    let cell = clamp(vec2<i32>(floor(grid)), vec2<i32>(0, 0), vec2<i32>(last, last));
    let along = clamp(grid - vec2<f32>(cell), vec2<f32>(0.0), vec2<f32>(1.0));
    let b = textureLoad(relief_texture, cell + vec2<i32>(1, 0), 0);
    let c = textureLoad(relief_texture, cell + vec2<i32>(0, 1), 0);
    let sb = surface_of(b);
    let sc = surface_of(c);
    if (along.x + along.y <= 1.0) {
        let a = textureLoad(relief_texture, cell, 0);
        let sa = surface_of(a);
        return Ground(sa + (sb - sa) * along.x + (sc - sa) * along.y, a.w + (b.w - a.w) * along.x + (c.w - a.w) * along.y);
    }
    let d = textureLoad(relief_texture, cell + vec2<i32>(1, 1), 0);
    let sd = surface_of(d);
    return Ground(sd + (sc - sd) * (1.0 - along.x) + (sb - sd) * (1.0 - along.y), d.w + (c.w - d.w) * (1.0 - along.x) + (b.w - d.w) * (1.0 - along.y));
}

// Which smaller copy of each tiled texture suits a pixel that covers one unit of ground: the
// power of two of how many texels it has a unit (texels a side over the size of one copy).
const DETAIL_LEVEL: f32 = 4.830;
const FIELD_LEVEL: f32 = -1.731;
const PATTERN_LEVEL: f32 = 2.541;
const ROCK_LEVEL: f32 = 2.715;
// The ground's pattern is too small to see once a pixel covers this many units.
const PATTERN_FAR: f32 = 7.0;

// The ground's color, lit by its `surface` (`surface_of`), standing `height` high.
fn shade_terrain(input: TerrainOutput, surface: vec4<f32>, height: f32) -> vec4<f32> {
    // Everything here that needs screen-space derivatives or the fog texture comes first,
    // before any of it depends on the ground.
    let fog = textureSample(fog_texture, fog_sampler, input.fog_coordinates).r;
    let sight = 0.18 + 0.82 * fog;
    let footprint = length(fwidth(input.world));
    let smooth_normal = normalize(surface.xyz);
    // How much close-up detail shows: all of it when a pixel covers well under a unit of
    // ground, none by the time it covers a unit and a half.
    let near = 1.0 - smoothstep(0.25, 1.5, footprint);
    let above_water = height - globals.terrain_scale.w;
    let across = dpdx(input.world);
    let down = dpdy(input.world);
    let height_across = dpdx(height);
    let height_down = dpdy(height);
    // Seabed so deep that the water drawn over it lets none of it show: under a twentieth of the
    // light gets down and back up in any color, and the water covers all but a few hundredths
    // of that. Its grass, rock and sand are not worked out for nothing: a plain floor in the
    // same hue stands in, which on a sea view saves most of the ground's cost.
    let deep = water_transmittance(-above_water);
    if (max(deep.r, max(deep.g, deep.b)) < DEEP_SEABED) {
        let sea_floor = climate.dirt_damp.rgb * climate.sky.rgb * GROUND_AMBIENT * deep / max(dot(deep, vec3<f32>(1.0 / 3.0)), 0.05);
        return vec4<f32>(tone(as_seen(strategic_sight(sea_floor * sight, fog, input.fog_coordinates), input.relative, input.world)), 1.0);
    }
    // How many units of ground a pixel covers along its longer side, as a power of two: which of
    // a tiled texture's smaller copies to read is this and the size of one copy (`FIELD_LEVEL` and the like).
    // Worked out by hand so that a texture is read only where it would show.
    let covers = 0.5 * log2(max(dot(across, across), dot(down, down)));
    // The close-up patterns, on high quality, as long as they are big enough to see.
    var detail = vec4<f32>(0.0);
    if (near > 0.0 && high_quality()) {
        detail = textureSampleLevel(detail_texture, wave_sampler, input.world / DETAIL_SIZE, covers + DETAIL_LEVEL) - vec4<f32>(0.5);
    }
    // Where each kind of ground lies (ground.rs), looked up at two sizes, the larger turned, so
    // that neither's repeats show; and the ground's pattern as seen from play height, at two
    // sizes for the same reason, the larger fainter. The pattern is drawn as lit from where the
    // sun stands, so it is never turned.
    let kinds = textureSampleLevel(field_texture, wave_sampler, input.world / FIELD_SIZE, covers + FIELD_LEVEL);
    let far = smoothstep(1.5, 7.0, footprint);
    let wide = textureSampleLevel(field_texture, wave_sampler, vec2<f32>(input.world.y, -input.world.x) / (FIELD_SIZE * 4.7) + vec2<f32>(0.37, 0.11), covers + FIELD_LEVEL - 2.23);
    var pattern = vec4<f32>(0.0);
    if (footprint < PATTERN_FAR) {
        pattern = textureSampleLevel(pattern_texture, wave_sampler, input.world / PATTERN_SIZE, covers + PATTERN_LEVEL) - vec4<f32>(0.5);
    }
    if (footprint < PATTERN_FAR * 3.3 && high_quality()) {
        let larger = textureSampleLevel(pattern_texture, wave_sampler, input.world / (PATTERN_SIZE * 3.3) + vec2<f32>(0.23, 0.61), covers + PATTERN_LEVEL - 1.72) - vec4<f32>(0.5);
        pattern = pattern * vec4<f32>(0.7, 0.8, 0.8, 0.8) + larger * vec4<f32>(0.5, 0.7, 0.7, 0.7);
    }
    // Favor broad relief and color patches as the close detail fades. Ease out again
    // in the strategic view, and keep the treatment inland so the surf stays distinct.
    let play_contrast = smoothstep(0.25, 0.65, footprint)
        * (1.0 - smoothstep(2.5, 6.0, footprint))
        * smoothstep(5.0, 14.0, above_water);
    let normal = smooth_normal;
    // The same sky and sun as units: the sky's light by how open the ground is to it, and the
    // sun's where no hill stands in its way.
    let land = land_at(input.world);
    let ambient = mix(climate.ground_bounce.rgb, climate.sky.rgb, normal.z * 0.5 + 0.5) * mix(0.35, 1.0, land.g) * GROUND_AMBIENT;
    let light = ambient + climate.sun.rgb * max(dot(normal, LIGHT), 0.0) * land.r * cloud_light(input.world) * GROUND_SUN
        + blast_light(input.relative, normal);

    // Grass, darker in the lows and drier on the heights, in soft patches.
    let t = clamp((height + 36.0) / 72.0, 0.0, 1.0);
    let growth = mix(kinds.r, wide.r, 0.45 + 0.4 * far);
    // Edges between one kind of ground and another follow the ground's own bumps, so that they
    // are ragged and crisp rather than airbrushed.
    let ragged = pattern.a * 0.22 + (kinds.a - 0.5) * 0.10;
    let damp = land.b;
    var base = mix(climate.grass_low.rgb, climate.grass_high.rgb, clamp(t * 0.55 + growth * 0.6 - 0.05, 0.0, 1.0));
    base = base * (0.86 + 0.28 * growth) * (1.0 + (kinds.a - 0.5) * 0.12);
    base = base * (1.0 + (growth - 0.5) * 0.2 * play_contrast);
    // Damp ground is lusher and darker, and dry sunny slopes paler and yellower.
    base = mix(base, climate.grass_dry.rgb, smoothstep(0.5, 0.85, land.r * (1.0 - damp)) * smoothstep(0.45, 0.85, growth) * 0.45);
    base = mix(base, climate.grass_lush.rgb, damp * 0.45);
    // Open meadow, paler and yellower, and at the other end dark scrub, in clumps, more of it
    // where it is damp.
    let grown = mix(kinds.g, wide.g, 0.3 + 0.5 * far) + ragged;
    let meadow = 1.0 - smoothstep(0.24, 0.32, grown);
    base = mix(base, mix(climate.grass_high.rgb, climate.grass_dry.rgb, 0.55) * 1.05, meadow * 0.55);
    let scrub = smoothstep(0.70, 0.78, grown + damp * 0.12);
    base = mix(base, mix(climate.grass_lush.rgb, climate.grass_low.rgb, 0.35) * 0.82, scrub * 0.72);
    // Bare earth, more of it in some climates (dirt's last component), and gravel on dry ground.
    let worn = mix(kinds.b, wide.b, 0.25 + 0.5 * far) + ragged;
    let bare_from = 0.80 - climate.dirt.w * 0.75 + damp * 0.1;
    let bare = smoothstep(bare_from, bare_from + 0.06, worn) * (1.0 - scrub * 0.7);
    base = mix(base, mix(climate.dirt.rgb, climate.dirt_damp.rgb, damp * 0.8) * (0.82 + 0.36 * growth), bare * 0.85);
    let gravel = (1.0 - smoothstep(0.12, 0.18, worn)) * (1.0 - damp);
    base = mix(base, mix(climate.pebble.rgb, climate.dirt.rgb, 0.4), gravel * 0.7);
    // The pattern of each: tussocks, or clods and stones; and finer blades and grit close up.
    let stony = max(bare, gravel);
    base = base * (1.0 + mix(pattern.r * (1.2 + 0.7 * scrub), pattern.g * 1.35, stony));
    base = base * (1.0 + mix(detail.r * 1.1, detail.g * 1.2, stony));
    // Wind running across the grass: long, soft bands of lighter and darker grass, drawn out
    // across the wind and moving with it, from close up to the middle distance.
    let windswept = 1.0 - smoothstep(0.6, 2.5, footprint);
    if (high_quality() && windswept > 0.0) {
        let along = dot(input.world, WIND);
        let across_wind = dot(input.world, vec2<f32>(-WIND.y, WIND.x));
        let gust = value_noise(vec2<f32>(along / 28.0 - globals.water.x * 0.3, across_wind / 90.0));
        base = base * (1.0 + (gust - 0.5) * GRASS_WIND * windswept * (1.0 - stony));
    }
    // Rock where it is steep: broken blocks, laid on the face as seen from the side it faces, so
    // that they do not smear down a cliff as a pattern laid from above would, in broad beds of
    // lighter and darker stone.
    let steep = smoothstep(0.17, 0.30, 1.0 - smooth_normal.z + ragged * 0.35);
    let rock_tint = mix(climate.rock.rgb, climate.rock_warm.rgb, smoothstep(0.3, 0.7, growth));
    if (steep > 0.0) {
        let level = max(covers, 0.5 * log2(max(height_across * height_across, height_down * height_down) + 0.0001)) + ROCK_LEVEL;
        let east = textureSampleLevel(pattern_texture, wave_sampler, vec2<f32>(input.world.y, height) / ROCK_SIZE, level).b;
        let north = textureSampleLevel(pattern_texture, wave_sampler, vec2<f32>(input.world.x, height) / ROCK_SIZE, level).b;
        let sided = smooth_normal.xy * smooth_normal.xy;
        let blocks = mix(north, east, smoothstep(0.35, 0.65, sided.x / max(sided.x + sided.y, 0.0001))) - 0.5;
        let beds = value_noise(vec2<f32>(height / 11.0 + growth * 1.5, 3.5)) * 0.65 + value_noise(vec2<f32>(height / 3.7 + kinds.a, 9.5)) * 0.35;
        // Ledges hold a little soil and growth.
        let ledge = smoothstep(0.55, 0.8, smooth_normal.z + ragged * 0.6);
        let stone = mix(rock_tint * (0.72 + 0.56 * beds), base, ledge * 0.35);
        // Fainter from afar, where the blocks' repeats would show as courses of brick.
        base = mix(base, stone * (1.0 + blocks * mix(2.0, 0.5, smoothstep(0.8, 4.0, footprint))), steep);
    }
    // Scree in the hollows at the foot of slopes: broken stone, paler, in a pebbly spread.
    let foot = smoothstep(0.04, 0.16, surface.w + ragged * 0.2) * smoothstep(0.04, 0.14, 1.0 - smooth_normal.z) * (1.0 - steep);
    base = mix(base, mix(climate.pebble.rgb, rock_tint, 0.5) * (1.0 + pattern.g * 2.2), foot * 0.75);
    // A salt pan over all the low ground, its edge ragged, crusted in paler and duller patches.
    if (climate.sand.w > 0.0) {
        let salt = (1.0 - smoothstep(-5.0, 5.0, height - climate.sand.w + ragged * 30.0)) * (1.0 - steep);
        let crust = climate.sand.rgb * (0.84 + 0.26 * growth) * (1.0 - 0.16 * bare) * (1.0 + pattern.g * 0.7 + detail.g * 0.6);
        base = mix(base, crust, salt * 0.94);
    }
    // Sand along the shore, a little above the water, rippled by the wind: a beach a few
    // strides wide along the water's edge (the shore field), its inland edge wandering.
    let sand_detail = 1.0 + detail.a * 0.45;
    if (above_water < 9.0) {
        let beach = -shore_distance(input.world) + (value_noise(input.world / 23.0) - 0.5) * 10.0;
        let sandy = (1.0 - smoothstep(7.0, 15.0, beach)) * (1.0 - smoothstep(4.0, 9.0, above_water));
        base = mix(base, climate.sand.rgb * sand_detail, sandy * (1.0 - steep));
    }

    // Hollows and the feet of slopes are darker, crests a little lighter, so that the shape of
    // the land reads from far away.
    let crease = clamp(surface.w * 2.5, -0.25, 0.45);
    // The land map's openness darkens broad valleys; this adds the grid's finer creases.
    let hollows = 1.0 - max(crease, 0.0) * 0.3 + max(-crease, 0.0) * 0.25;
    // Center the extra directional contrast on flat sunlit ground so it keeps its brightness.
    let relief_light = max(dot(smooth_normal, LIGHT), 0.0) * land.r;
    let relief_contrast = 1.0 + (relief_light - LIGHT.z) * 0.22 * play_contrast;
    var color = base * light * hollows * relief_contrast;
    let time = globals.water.x;
    let depth = -above_water;
    if (depth > 0.0) {
        // Under water, light that comes down to the seabed and back up loses its reds first.
        // The water's surface, drawn over it, takes away the rest by how much is lost on the
        // whole, so here only the hue shifts.
        let through = water_transmittance(depth);
        color = color * through / max(dot(through, vec3<f32>(1.0 / 3.0)), 0.05);
        // Rippling light on the shallow seabed, close up only.
        if (high_quality()) {
            let caustic = caustics(input.world, time);
            color = color + climate.sun.rgb * caustic * 0.5 * exp(-depth / 4.0) * smoothstep(0.0, 0.6, depth) * near;
        }
    } else {
        // Sand the waves wash over is darker and glossier, up to where the last one reached.
        let inland = -shore_distance(input.world);
        if (inland < 5.5) {
            let wander = select(0.5, value_noise(input.world / 40.0), high_quality());
            let reach = 3.0 + 2.5 * (0.5 + 0.5 * sin(time * 0.8 + wander * 6.0));
            let wet = (1.0 - smoothstep(reach * 0.6, reach, inland)) * (1.0 - steep);
            color = color * mix(1.0, 0.62, wet);
        }
    }
    return vec4<f32>(tone(as_seen(strategic_sight(color * sight, fog, input.fog_coordinates), input.relative, input.world)), 1.0);
}

// How far, in world units, a point on the map is from the water's edge: positive out to sea,
// negative inland, up to the shore field's range either way.
const SHORE_RANGE: f32 = 128.0;

fn shore_distance(world: vec2<f32>) -> f32 {
    let side = f32(textureDimensions(shore_texture).x);
    let map = f32(globals.terrain_grid.w - 1) * globals.terrain_origin.w;
    let coordinates = (world / map * (side - 1.0) + 0.5) / side;
    return (textureSampleLevel(shore_texture, fog_sampler, coordinates, 0.0).r * 2.0 - 1.0) * SHORE_RANGE;
}

// How much light of each color gets down through water this deep and back up again.
fn water_transmittance(depth: f32) -> vec3<f32> {
    return exp(-climate.absorption.rgb * 2.0 * max(depth, 0.0));
}

// Light focused by the waves into a moving net on the seabed: bright where two drifting
// layers of noise agree.
fn caustics(world: vec2<f32>, time: f32) -> f32 {
    let a = value_noise(world / 6.0 + vec2<f32>(time * 0.31, time * 0.17));
    let b = value_noise(world / 7.5 - vec2<f32>(time * 0.23, -time * 0.29));
    return pow(1.0 - abs(a - b), 10.0);
}

// What is in sight is lit up, fullest when zoomed out, so that the viewer's vision reads as bright
// bubbles over the darker land it cannot see. The light is mostly of the ground's own hue, so that
// grass stays green and the sea blue. Without fog of war there is nothing to show.
fn strategic_sight(color: vec3<f32>, fog: f32, coordinates: vec2<f32>) -> vec3<f32> {
    let has_fog = select(0.0, 1.0, globals.terrain_scale.z > 0.0);
    var wash = 0.0;
    if (globals.water.z > 0.0 && has_fog > 0.0) {
        // The fog grid is coarse, so its cells would show as steps. Averaging a ring of samples
        // and taking a narrow band of the result rounds them into smooth bubbles.
        let texel = 1.0 / vec2<f32>(textureDimensions(fog_texture));
        var total = textureSampleLevel(fog_texture, fog_sampler, coordinates, 0.0).r * 2.0;
        for (var index = 0; index < 10; index = index + 1) {
            let angle = f32(index) * 0.6283185;
            let offset = vec2<f32>(cos(angle), sin(angle)) * texel * 1.6;
            total = total + textureSampleLevel(fog_texture, fog_sampler, coordinates + offset, 0.0).r;
        }
        wash = globals.water.z * smoothstep(0.72, 0.8, total / 12.0);
    }
    let dimmed = color * mix(1.0, 0.82, globals.water.z * has_fog * (1.0 - wash));
    let hue = color / max(max(color.r, max(color.g, color.b)), 0.02);
    // Gentler still up close, where the ground's own colors matter more than the bubble's edge.
    let lift = wash * (0.5 + 0.5 * wash);
    return dimmed * (1.0 + 0.35 * lift) + (hue * 0.075 + vec3<f32>(0.015, 0.015, 0.01)) * lift;
}

// ---- Water ----

struct WaterOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) relative: vec3<f32>,
    @location(1) world: vec2<f32>,
    // How deep the water is here.
    @location(2) depth: f32,
    @location(3) fog_coordinates: vec2<f32>,
};

const FOAM_COLOR: vec3<f32> = vec3<f32>(0.85, 0.90, 0.92);
// How far out from the water's edge foam is worked out at all: its bands fade by e every 12
// units, so are a hundredth of their strength by here.
const FOAM_REACH: f32 = 56.0;
// Where the water's glints come from: the bright sky ahead of the camera, which looks north,
// low over the horizon, rather than the sun, which is behind it, so that they show in the
// usual view.
const GLINT_LIGHT: vec3<f32> = vec3<f32>(-0.20, 0.80, 0.565);
const GLINT_COLOR: vec3<f32> = vec3<f32>(1.0, 0.96, 0.88);

@vertex
fn vs_water(@builtin(vertex_index) index: u32) -> WaterOutput {
    let point = grid_point(index);
    let size = u32(globals.water.y);
    // How deep the water is over the ground as the terrain draws it, coarser far away.
    let ground = drawn_height(vec2<i32>(i32(index % size), i32(index / size)));
    let level = globals.terrain_scale.w;
    let relative = vec3<f32>(globals.terrain_origin.xy + point.offset, level - globals.terrain_origin.z);
    var out: WaterOutput;
    out.clip = globals.view_proj * vec4<f32>(relative, 1.0);
    out.relative = relative;
    out.world = vec2<f32>(point.sample) * globals.terrain_origin.w;
    out.depth = level - ground;
    out.fog_coordinates = vec2<f32>(point.sample) * globals.terrain_scale.z;
    return out;
}

// The slope of the long swells, east and north: four trains of waves, each as fast as deep
// water carries waves of its length, fading out once they are too small on screen to see.
// Written out train by train rather than looped over an array: a loop of no fixed length over
// a local array keeps the array in memory on some graphics cards (Apple's among them), which
// for every pixel of sea cost far more than the waves themselves.
fn swell_slope(at: vec2<f32>, time: f32, footprint: f32) -> vec2<f32> {
    // Direction (east, north), length in world units, and steepness.
    var slope = swell_train(at, time, footprint, vec2<f32>(0.83, 0.55), 95.0, 0.07)
        + swell_train(at, time, footprint, vec2<f32>(0.37, 0.93), 61.0, 0.06);
    // On low quality, the two longest only.
    if (high_quality()) {
        slope = slope + swell_train(at, time, footprint, vec2<f32>(0.98, -0.20), 38.0, 0.05)
            + swell_train(at, time, footprint, vec2<f32>(-0.45, 0.89), 24.0, 0.04);
    }
    return slope;
}

fn swell_train(at: vec2<f32>, time: f32, footprint: f32, direction: vec2<f32>, length: f32, steepness: f32) -> vec2<f32> {
    let wavenumber = 6.2831853 / length;
    let speed = sqrt(9.8 * wavenumber);
    let phase = dot(direction, at) * wavenumber - speed * time;
    let shown = 1.0 - smoothstep(length / 26.0, length / 9.0, footprint);
    return direction * steepness * cos(phase) * shown;
}

// The small waves' slope, from two copies of their texture drifting across each other.
fn chop_slope(at: vec2<f32>, time: f32) -> vec2<f32> {
    let first = textureSample(wave_texture, wave_sampler, at / 52.0 + vec2<f32>(0.011, 0.017) * time).rg * 2.0 - 1.0;
    var slope = first * 0.32;
    if (high_quality()) {
        let turned = vec2<f32>(at.x * 0.8 - at.y * 0.6, at.x * 0.6 + at.y * 0.8);
        let second = textureSample(wave_texture, wave_sampler, turned / 19.0 - vec2<f32>(0.02, 0.031) * time).rg * 2.0 - 1.0;
        slope = slope + second * 0.22;
    }
    // Calmer and choppier stretches, so that the texture's repeats do not line up into a grid.
    if (high_quality()) {
        slope = slope * (0.55 + 0.9 * value_noise(at / 170.0 + vec2<f32>(time * 0.01, 0.0)));
    }
    return slope;
}

// How much of an explosion's light the water's body scatters back up, before foam.
const WATER_BLAST_LIT: f32 = 0.14;

// World units one copy of the sea's lanes of livelier water spans, and how much of the light is
// left on water in a ship's shadow.
const SEA_LANES: f32 = 1300.0;
const SEA_SHADE: f32 = 0.5;
// How far the lanes carry the swells' crests out of line, in world units.
const SWELL_BEND: f32 = 420.0;

// As `sun_reaches`, for flat water, which cannot shade itself: one filtered look at the map.
fn sun_reaches_flat(relative: vec3<f32>) -> f32 {
    let mapped = globals.sun_view_proj * vec4<f32>(relative, 1.0);
    let across = mapped.xy;
    let edge = max(abs(across.x), abs(across.y));
    if (edge >= 1.0) {
        return 1.0;
    }
    let lit = textureSampleCompareLevel(sun_depth, sun_sampler, vec2<f32>(across.x * 0.5 + 0.5, 0.5 - across.y * 0.5), mapped.z - SUN_DEPTH_BIAS);
    return mix(lit, 1.0, smoothstep(globals.sun_map.z, 1.0, edge));
}

@fragment
fn fs_water(input: WaterOutput) -> @location(0) vec4<f32> {
    let time = globals.water.x;
    let at = input.world;
    // Everything here that needs screen-space derivatives or textures comes first.
    let footprint = length(fwidth(at));
    let chop = chop_slope(at, time);
    let fog = textureSample(fog_texture, fog_sampler, input.fog_coordinates).r;
    let from_shore = shore_distance(at);
    // Stretches of livelier and calmer water, drifting slowly down the wind (ground.rs' field).
    // Low quality does without, and without ships' shadows on the water.
    var lanes = vec4<f32>(0.5);
    if (high_quality()) {
        lanes = textureSampleLevel(field_texture, wave_sampler, (at - WIND * time * 2.5) / SEA_LANES, log2(footprint) - 2.0);
    }

    // The lanes bend the long swells' crests and swell some more than others, so that they never
    // line up into stripes.
    let swell = swell_slope(at + (lanes.rb - 0.5) * SWELL_BEND, time, footprint) * (0.45 + 1.5 * lanes.g);
    let slope = swell + chop * (0.6 + 0.8 * lanes.g);
    let normal = normalize(vec3<f32>(-slope, 1.0));
    let to_eye = normalize(-input.relative);
    // A wave tilted out of sight is hidden behind the one before it, so no pixel shows one.
    let facing = max(dot(normal, to_eye), to_eye.z * 0.7);

    // What comes up from below: deep water's own color, more of it the less light gets
    // through. The seabed, drawn already, shows through the rest.
    let depth = max(input.depth, 0.0);
    let through = dot(water_transmittance(depth), vec3<f32>(1.0 / 3.0));
    let cover = clamp(1.0 - through, 0.0, 0.97);

    // The sky, mirrored more at a glancing angle.
    let mirrored = reflect(-to_eye, normal);
    let sky = mix(climate.sky_horizon.rgb, climate.sky_zenith.rgb, sqrt(clamp(mirrored.z, 0.0, 1.0)));
    let fresnel = 0.03 + 0.97 * pow(1.0 - facing, 5.0);

    // Glints of the bright sky, sharp close up and a soft sheen further out, where one pixel
    // covers many waves.
    let roughness = clamp(0.1 + footprint * 0.025, 0.1, 0.55);
    let halfway = normalize(GLINT_LIGHT + to_eye);
    let rough2 = roughness * roughness;
    let spread = dot(normal, halfway) * dot(normal, halfway) * (rough2 - 1.0) + 1.0;
    let glint = min(rough2 / (3.14159 * spread * spread) * max(dot(normal, GLINT_LIGHT), 0.0) * fresnel * 0.3, 2.0);

    // Foam: a thin line lapping at the edge, and bands that roll in towards the beach and fade
    // further out, both broken up. Fine foam fades out when it is too small on screen to keep.
    // Out at sea, past where any band reaches, none of it is worked out.
    var foam = 0.0;
    if (from_shore < FOAM_REACH) {
        // Low quality breaks the foam up with one layer of noise instead of two.
        let breakup = value_noise(at / 7.0 + vec2<f32>(time * 0.12, -time * 0.07));
        var drift = breakup;
        if (high_quality()) {
            drift = value_noise(at / 23.0 + vec2<f32>(-time * 0.05, time * 0.04)) * 0.6 + breakup * 0.4;
        }
        let edge_width = max(2.5, footprint * 1.5);
        let lapping = 1.0 - smoothstep(0.0, edge_width * (0.8 + 0.6 * breakup), from_shore);
        // Each band has a sharp front towards the beach and trails off behind it, and wanders a
        // little along the coast.
        let wave = fract(from_shore / 16.0 + time * 0.22 + breakup * 0.5);
        let rolling = smoothstep(0.55, 0.9, wave) * (1.0 - smoothstep(0.9, 0.97, wave));
        let patchy = smoothstep(0.25, 0.75, drift);
        let bands = rolling * patchy * exp(-from_shore / 12.0) * (1.0 - smoothstep(3.0, 8.0, footprint));
        foam = clamp(max(lapping * 0.85, bands * 0.6), 0.0, 1.0) * step(0.0, from_shore);
    }

    // Colors premultiplied by how much they cover.
    // Under a cloud's shadow the water is duller: less light scattered up from within, and fewer
    // glints.
    var clouded = cloud_light(at);
    // Ships and aircraft shade the water beside them.
    if (globals.sun_map.x > 0.5 && high_quality()) {
        clouded = clouded * mix(SEA_SHADE, 1.0, sun_reaches_flat(input.relative));
    }
    // The sun shines into the backs of the waves turned to it, which glow greener, and the sides
    // turned away are darker, so that the swell has shape from above.
    let toward_sun = dot(-slope, LIGHT.xy);
    let body = climate.water_deep.rgb * (0.88 + 0.3 * lanes.r) * (1.0 + clamp(toward_sun * 2.6, -0.45, 0.9))
        + vec3<f32>(0.0, 0.055, 0.05) * max(toward_sun, 0.0) * 2.0;
    var color = body * cover * (1.0 - fresnel) * clouded + sky * fresnel * mix(1.0, clouded, 0.5) + GLINT_COLOR * glint * clouded;
    var alpha = 1.0 - (1.0 - cover) * (1.0 - fresnel);
    // Whitecaps where the livelier water stands steepest, broken up, close enough to see.
    if (high_quality() && footprint < 2.5) {
        let steep = length(chop + swell) + lanes.g * 0.12;
        let caps = smoothstep(0.36, 0.50, steep) * smoothstep(0.45, 0.75, value_noise(at / 2.3 + chop * 6.0)) * (1.0 - smoothstep(1.2, 2.5, footprint));
        foam = max(foam, caps * 0.55 * step(12.0, from_shore));
    }
    color = mix(color, FOAM_COLOR * mix(0.6, 1.0, clouded), foam);
    alpha = mix(alpha, 1.0, foam);
    // Explosions light the water about them a little, and its foam fully.
    if (globals.post.z > 0.0) {
        color = color + blast_light(input.relative, normal) * (cover * WATER_BLAST_LIT + foam * 0.8);
    }

    // Sight and the film curve work on the color as it looks, before it is multiplied again.
    let sight = 0.18 + 0.82 * fog;
    let shown = color / max(alpha, 0.001) * sight;
    return vec4<f32>(tone(as_seen(strategic_sight(shown, fog, input.fog_coordinates), input.relative, at)) * alpha, alpha);
}

// ---- Sky ----

// One triangle over the whole screen, at the far plane (0, as depth is reversed), drawn only
// where nothing else has been: the sky, and the dark round the map.
struct SkyOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) direction: vec3<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) index: u32) -> SkyOutput {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    var out: SkyOutput;
    out.clip = vec4<f32>(corner, 0.0, 1.0);
    // A point on the near plane under this corner, relative to the camera at the origin.
    let near = globals.inverse_view_proj * vec4<f32>(corner, 1.0, 1.0);
    out.direction = near.xyz / near.w;
    return out;
}

@fragment
fn fs_sky(input: SkyOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(tone(beyond_the_map(normalize(input.direction))), 1.0);
}

// ---- Selection box ----

@vertex
fn vs_box(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    let corner = corners[index % 6u];
    let edge = index / 6u;
    let lo = globals.selection_box.xy;
    let hi = globals.selection_box.zw;
    let thickness = 3.0 / globals.viewport_lod.xy;
    var min_corner = lo;
    var max_corner = hi;
    if (edge == 0u) {
        max_corner.y = lo.y + thickness.y;
    } else if (edge == 1u) {
        min_corner.y = hi.y - thickness.y;
    } else if (edge == 2u) {
        max_corner.x = lo.x + thickness.x;
    } else {
        min_corner.x = hi.x - thickness.x;
    }
    return vec4<f32>(mix(min_corner, max_corner, corner), 1.0, 1.0);
}

@fragment
fn fs_box() -> @location(0) vec4<f32> {
    return vec4<f32>(on_screen(vec3<f32>(0.55, 1.0, 0.55)), 1.0);
}
