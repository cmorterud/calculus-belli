// The map editor's 3D view (assets/web/map-editor.js): the ground as the game made it, with its
// picture laid over it, and the trees, rocks, deposits, vents and starts standing on it. Heights are
// true to the match, so a hill here is the hill an army sees.

const GROUND = `#version 300 es
uniform mat4 seen; in vec3 place; in vec2 spot; out vec2 over; out float far;
void main() { gl_Position = seen * vec4(place, 1.0); over = spot; far = gl_Position.w; }`;
const PICTURE = `#version 300 es
precision highp float; uniform sampler2D picture; uniform float side; in vec2 over; in float far; out vec4 color;
void main() {
  vec3 ground = over.x < 0.0 ? vec3(0.10, 0.09, 0.08) : texture(picture, over).rgb;
  color = vec4(mix(ground, vec3(0.043, 0.051, 0.047), smoothstep(1.1, 3.2, far / side) * 0.6), 1.0);
}`;
// Small things: each a shape of its own (a cone, a lump, a gem) at a place, in a size and a color.
const THINGS = `#version 300 es
uniform mat4 seen; in vec3 corner; in vec3 facing; in vec3 place; in vec3 size; in vec3 tint; out vec3 shade;
void main() {
  gl_Position = seen * vec4(place + corner * size, 1.0);
  shade = tint * (0.55 + 0.6 * max(dot(normalize(facing), normalize(vec3(-0.5, 0.45, 0.75))), 0.0));
}`;
const PLAIN = `#version 300 es
precision highp float; in vec3 shade; out vec4 color; void main() { color = vec4(shade, 1.0); }`;

const multiply = (a, b) => Array.from({ length: 16 }, (_, at) => [0, 1, 2, 3].reduce((sum, k) => sum + a[k * 4 + (at % 4)] * b[Math.floor(at / 4) * 4 + k], 0));
const minus = (a, b) => a.map((value, axis) => value - b[axis]);
const dot = (a, b) => a.reduce((sum, value, axis) => sum + value * b[axis], 0);
const cross = ([ax, ay, az], [bx, by, bz]) => [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx];
const unit = (a) => { const long = Math.hypot(...a) || 1; return a.map((value) => value / long); };

/** A ring of `sides` corners at the bottom meeting at a tip, and at another below if it is a gem. */
const spike = (sides, low) => {
  const faces = [];
  for (let side = 0; side < sides; side++) {
    const [a, b] = [side, side + 1].map((step) => { const turn = (step / sides) * Math.PI * 2; return [Math.cos(turn), Math.sin(turn), low ? 0.5 : 0]; });
    for (const [one, two, tip] of [[a, b, [0, 0, 1]], ...(low ? [[b, a, [0, 0, 0]]] : [])]) {
      const facing = unit(cross(minus(two, one), minus(tip, one)));
      for (const corner of [one, two, tip]) faces.push(...corner, ...facing);
    }
  }
  return new Float32Array(faces);
};

export const mapView = (canvas) => {
  const gl = canvas.getContext('webgl2', { antialias: true });
  if (!gl) throw new Error('This browser cannot show the map in 3D. Play it to look round it.');
  const program = (vertex, fragment) => {
    const made = gl.createProgram();
    for (const [kind, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(made, shader);
    }
    gl.linkProgram(made);
    return made;
  };
  const ground = program(GROUND, PICTURE);
  const things = program(THINGS, PLAIN);
  const fill = (target, buffer, data) => { gl.bindBuffer(target, buffer); gl.bufferData(target, data, gl.DYNAMIC_DRAW); };
  const attribute = (from, name, size, stride, offset, each = 0) => {
    const where = gl.getAttribLocation(from, name);
    gl.enableVertexAttribArray(where);
    gl.vertexAttribPointer(where, size, gl.FLOAT, false, stride * 4, offset * 4);
    gl.vertexAttribDivisor(where, each);
  };

  const mesh = { shape: gl.createVertexArray(), corners: gl.createBuffer(), faces: gl.createBuffer(), count: 0, cut: 0 };
  gl.bindVertexArray(mesh.shape);
  gl.bindBuffer(gl.ARRAY_BUFFER, mesh.corners);
  attribute(ground, 'place', 3, 5, 0);
  attribute(ground, 'spot', 2, 5, 3);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, mesh.faces);
  const kind = (form) => {
    const shape = gl.createVertexArray();
    const [corners, each] = [gl.createBuffer(), gl.createBuffer()];
    gl.bindVertexArray(shape);
    fill(gl.ARRAY_BUFFER, corners, form);
    attribute(things, 'corner', 3, 6, 0);
    attribute(things, 'facing', 3, 6, 3);
    gl.bindBuffer(gl.ARRAY_BUFFER, each);
    attribute(things, 'place', 3, 9, 0, 1);
    attribute(things, 'size', 3, 9, 3, 1);
    attribute(things, 'tint', 3, 9, 6, 1);
    return { shape, each, corners: form.length / 6, count: 0 };
  };
  const cones = kind(spike(7, false));
  const gems = kind(spike(6, true));
  const picture = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, picture);
  for (const [name, value] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, name, value);

  let side = 0;
  let heightOf = () => 300;
  const camera = { turn: -0.5, tilt: 0.75, far: 1.5, x: 0.5, y: 0.46 };
  const reset = () => { Object.assign(camera, { turn: -0.5, tilt: 0.75, far: 1.5, x: 0.5, y: 0.46 }); draw(); };

  /** Shows a map as the game made it; `blue` has those of its starts that are Blue's, as text. */
  const show = ({ heights, units, cells, water, picture: image, trees, rocks, deposits, vents, starts, blue }) => {
    side = units;
    const across = cells + 1;
    // The sea is drawn as its surface, which the picture has colored by how deep it is.
    const surface = water === null ? -1000 : water;
    const at = (x, y) => Math.max(heights[y * across + x] / 16, surface);
    heightOf = (x, y) => at(Math.min(Math.round(x / 20), cells), Math.min(Math.round(y / 20), cells));
    // As fine as the map, up to 512 pieces a side.
    const step = Math.max(1, Math.ceil(cells / 512));
    const pieces = Math.ceil(cells / step);
    const row = pieces + 1;
    const corners = new Float32Array((row * row + row * 8) * 5);
    const put = (index, x, y, z, u, v) => corners.set([x, y, z, u, v], index * 5);
    for (let j = 0; j < row; j++) {
      for (let i = 0; i < row; i++) {
        const [x, y] = [Math.min(i * step, cells), Math.min(j * step, cells)];
        put(j * row + i, x * 20, y * 20, at(x, y), x / cells, 1 - y / cells);
      }
    }
    // The sides of the block the map stands on.
    const faces = new Uint32Array(pieces * pieces * 6 + pieces * 4 * 6);
    let next = 0;
    for (let j = 0; j < pieces; j++) for (let i = 0; i < pieces; i++) {
      const corner = j * row + i;
      faces.set([corner, corner + 1, corner + row, corner + 1, corner + row + 1, corner + row], next);
      next += 6;
    }
    let edge = row * row;
    for (const place of [(i) => [i, 0], (i) => [i, pieces], (i) => [0, i], (i) => [pieces, i]]) {
      for (let i = 0; i < row; i++) {
        const [x, y] = place(i).map((value) => Math.min(value * step, cells));
        put(edge + i * 2, x * 20, y * 20, at(x, y), -1, -1);
        put(edge + i * 2 + 1, x * 20, y * 20, 40, -1, -1);
        if (i < pieces) {
          const corner = edge + i * 2;
          faces.set([corner, corner + 1, corner + 2, corner + 1, corner + 3, corner + 2], next);
          next += 6;
        }
      }
      edge += row * 2;
    }
    gl.bindVertexArray(mesh.shape);
    fill(gl.ARRAY_BUFFER, mesh.corners, corners);
    fill(gl.ELEMENT_ARRAY_BUFFER, mesh.faces, faces);
    mesh.count = next;

    const stand = (places, size, tint) => places.flatMap(([x, y], index) => { const own = 0.8 + ((index * 37) % 10) / 22; return [x, y, heightOf(x, y) - 2, ...size.map((value) => value * own), ...tint]; });
    const load = (to, each) => { to.count = each.length / 9; fill(gl.ARRAY_BUFFER, to.each, new Float32Array(each)); };
    load(cones, stand(trees, [20, 20, 58], [0.16, 0.30, 0.13]));
    const mark = side / 120;
    const sides = starts.map(([x, y]) => [x, y, heightOf(x, y) + mark * 1.5, mark * 0.9, mark * 0.9, mark * 2.4, ...(blue.has(`${x},${y}`) ? [0.24, 0.47, 1] : [0.91, 0.31, 0.24])]).flat();
    load(gems, [...stand(rocks, [22, 19, 22], [0.56, 0.54, 0.5]), ...stand(deposits, [mark * 0.42, mark * 0.42, mark], [0.52, 0.84, 0.36]), ...stand(vents, [mark * 0.5, mark * 0.5, mark * 1.1], [0.98, 0.73, 0.27]), ...sides]);

    gl.bindTexture(gl.TEXTURE_2D, picture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image);
    gl.generateMipmap(gl.TEXTURE_2D);
    draw();
  };

  let asked = false;
  const draw = () => {
    if (asked || canvas.hidden) return;
    asked = true;
    requestAnimationFrame(() => {
      asked = false;
      const box = canvas.getBoundingClientRect();
      if (!side || !box.width) return;
      const dense = Math.min(devicePixelRatio || 1, 2);
      const [wide, high] = [Math.round(box.width * dense), Math.round(box.height * dense)];
      if (canvas.width !== wide || canvas.height !== high) Object.assign(canvas, { width: wide, height: high });
      gl.viewport(0, 0, wide, high);
      gl.clearColor(0.043, 0.051, 0.047, 1);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.enable(gl.DEPTH_TEST);

      const target = [camera.x * side, camera.y * side, heightOf(camera.x * side, camera.y * side)];
      const away = camera.far * side;
      const eye = [target[0] + Math.sin(camera.turn) * Math.cos(camera.tilt) * away, target[1] - Math.cos(camera.turn) * Math.cos(camera.tilt) * away, target[2] + Math.sin(camera.tilt) * away];
      const back = unit(minus(eye, target));
      const right = unit(cross([0, 0, 1], back));
      const up = cross(back, right);
      const look = [right[0], up[0], back[0], 0, right[1], up[1], back[1], 0, right[2], up[2], back[2], 0, -dot(right, eye), -dot(up, eye), -dot(back, eye), 1];
      const [near, far] = [away / 60, away + side * 3];
      const open = 1 / Math.tan(0.36);
      // On a tall page, as wide a view as on a square one.
      const fit = Math.min(wide / high, 1);
      const through = [(open * fit) / (wide / high), 0, 0, 0, 0, open * fit, 0, 0, 0, 0, (far + near) / (near - far), -1, 0, 0, (2 * far * near) / (near - far), 0];
      const seen = new Float32Array(multiply(through, look));

      gl.useProgram(ground);
      gl.uniformMatrix4fv(gl.getUniformLocation(ground, 'seen'), false, seen);
      gl.uniform1f(gl.getUniformLocation(ground, 'side'), side);
      gl.bindTexture(gl.TEXTURE_2D, picture);
      gl.bindVertexArray(mesh.shape);
      gl.drawElements(gl.TRIANGLES, mesh.count, gl.UNSIGNED_INT, 0);
      gl.useProgram(things);
      gl.uniformMatrix4fv(gl.getUniformLocation(things, 'seen'), false, seen);
      for (const { shape, corners, count } of [cones, gems]) {
        gl.bindVertexArray(shape);
        if (count) gl.drawArraysInstanced(gl.TRIANGLES, 0, corners, count);
      }
    });
  };

  const clamp = (value, least, most) => Math.min(Math.max(value, least), most);
  const zoom = (by) => { camera.far = clamp(camera.far / by, 0.06, 2.4); draw(); };
  const along = (dx, dy) => {
    const pace = (camera.far * 0.8) / canvas.clientHeight;
    const [sin, cos] = [Math.sin(camera.turn), Math.cos(camera.turn)];
    camera.x = clamp(camera.x - (dx * cos + dy * sin) * pace, 0, 1);
    camera.y = clamp(camera.y - (dx * sin - dy * cos) * pace, 0, 1);
    draw();
  };
  const turn = (dx, dy) => {
    camera.turn -= dx * 0.006;
    camera.tilt = clamp(camera.tilt + dy * 0.005, 0.12, 1.5);
    draw();
  };
  const held = new Map();
  canvas.addEventListener('pointerdown', (event) => {
    canvas.setPointerCapture(event.pointerId);
    canvas.focus({ preventScroll: true });
    held.set(event.pointerId, [event.clientX, event.clientY]);
  });
  canvas.addEventListener('pointermove', (event) => {
    const was = held.get(event.pointerId);
    if (!was) return;
    const by = [event.clientX - was[0], event.clientY - was[1]];
    const before = [...held.values()];
    held.set(event.pointerId, [event.clientX, event.clientY]);
    if (held.size === 2) {
      const now = [...held.values()];
      const apart = ([a, b]) => Math.hypot(a[0] - b[0], a[1] - b[1]) || 1;
      zoom(apart(now) / apart(before));
      along(by[0] / 2, by[1] / 2);
    } else if (event.buttons & 6 || event.shiftKey) along(...by); else turn(...by);
  });
  for (const over of ['pointerup', 'pointercancel']) canvas.addEventListener(over, (event) => held.delete(event.pointerId));
  canvas.addEventListener('contextmenu', (event) => event.preventDefault());
  canvas.addEventListener('wheel', (event) => { event.preventDefault(); zoom(Math.exp(-event.deltaY * (event.deltaMode ? 0.05 : 0.0015))); }, { passive: false });
  canvas.addEventListener('keydown', (event) => {
    const does = { ArrowLeft: () => turn(-20, 0), ArrowRight: () => turn(20, 0), ArrowUp: () => turn(0, 15), ArrowDown: () => turn(0, -15), '+': () => zoom(1.25), '=': () => zoom(1.25), '-': () => zoom(0.8) }[event.key];
    if (!does) return;
    event.preventDefault();
    does();
  });
  new ResizeObserver(draw).observe(canvas);

  return { show, reset, zoom };
};
