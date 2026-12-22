// The graphics check: https://calculusbelli.com/?graphics-check plays the same match over and over,
// drawing it a little differently each time, and shows how evenly each way ran. It is for finding
// out why a browser's WebGPU is slow on a computer we cannot reach: no test machine gives Safari
// WebGPU, for one (docs/frame-budget.md).
//
// index.html loads this before the game, so that it can wrap the browser's graphics calls. The
// step it is at is kept for the tab, and each step is a fresh load of the page.
(() => {
  const KEY = 'graphics-check';
  const MATCH = '?map=highland&seed=7&watch&entrance=off&fog=off&bloom=off&gpu=';
  const STILL_MS = 5000, MOVING_MS = 5000, SETTLE_MS = 3000, START_MS = 60000;
  // Each leaves out or changes one part of the work, so whichever runs evenly names the part.
  const WAYS = [
    ['webgl', 'WebGL2'],
    ['webgpu', 'WebGPU as it is'],
    ['webgpu', 'Shown by drawing, not copying', 'blit'],
    ['webgpu', 'One sample a pixel', 'single-sample'],
    ['webgpu', 'The same draws every frame', 'same-draws'],
    ['webgpu', 'No shadow map', 'no-shadow-map'],
    ['webgpu', 'No uploads', 'no-uploads'],
    ['webgpu', 'One frame at a time', 'one-at-a-time'],
    ['webgpu', 'A quarter of the pixels', 'quarter'],
    ['webgpu', 'Nothing drawn (dark)', 'nothing'],
    ['webgpu', 'WebGPU as it is, again'],
  ];

  if (location.search === '?graphics-check') {
    sessionStorage.setItem(KEY, JSON.stringify({ step: 0, results: [] }));
    location.replace(`${location.pathname}${MATCH}${WAYS[0][0]}`);
    return;
  }
  const state = JSON.parse(sessionStorage.getItem(KEY));
  if (!WAYS[state.step] || location.search !== MATCH + WAYS[state.step][0]) {
    // Gone elsewhere in this tab: the check is over.
    sessionStorage.removeItem(KEY);
    return;
  }
  const [gpu, name, way] = WAYS[state.step];

  const errors = [];
  addEventListener('error', (event) => errors.push(String(event.message)));
  addEventListener('unhandledrejection', (event) => errors.push(String(event.reason)));
  let adapter = '', canvas = null, queue = null, frame = 0, inFlight = 0;
  // What the page asks of the graphics card, and the frames, since `measure` began.
  let frames = [], done = [], counts = {};
  const count = (what, by = 1) => { counts[what] = (counts[what] ?? 0) + by; };

  const wrap = (type, method, body) => {
    if (!window[type]) return;
    const original = window[type].prototype[method];
    window[type].prototype[method] = function (...args) {
      return body.call(this, (...changed) => original.apply(this, changed), ...args);
    };
  };

  wrap('HTMLCanvasElement', 'getContext', function (call, kind, ...rest) {
    const context = call(kind, ...rest);
    if (context && (kind === 'webgpu' || kind === 'webgl2')) {
      canvas = this;
      if (kind === 'webgl2') {
        const info = context.getExtension('WEBGL_debug_renderer_info');
        adapter = info ? context.getParameter(info.UNMASKED_RENDERER_WEBGL) : '';
      }
    }
    return context;
  });
  wrap('GPUAdapter', 'requestDevice', async function (call, descriptor) {
    const device = await call(descriptor);
    const { vendor, architecture, description } = this.info ?? {};
    adapter = [vendor, architecture, description].filter(Boolean).join(' ');
    device.addEventListener('uncapturederror', (event) => errors.push(event.error.message));
    queue = device.queue;
    return device;
  });

  if (way === 'quarter') {
    const ratio = devicePixelRatio / 2;
    // The game sizes its canvas by this where a browser has it, and by the ratio where not.
    delete ResizeObserverEntry.prototype.devicePixelContentBoxSize;
    Object.defineProperty(window, 'devicePixelRatio', { get: () => ratio });
  }
  if (way === 'single-sample') {
    wrap('GPUDevice', 'createTexture', (call, texture) => call(texture.sampleCount > 1 ? { ...texture, sampleCount: 1 } : texture));
    wrap('GPUDevice', 'createRenderPipeline', (call, pipeline) =>
      call(pipeline.multisample ? { ...pipeline, multisample: { ...pipeline.multisample, count: 1 } } : pipeline));
  }
  let drawingPass = '';
  wrap('GPUCommandEncoder', 'beginRenderPass', (call, pass) => {
    count('passes');
    drawingPass = pass.label;
    if (way !== 'single-sample') return call(pass);
    const colorAttachments = [...pass.colorAttachments].map((color) => {
      if (!color?.resolveTarget) return color;
      const { resolveTarget, ...rest } = color;
      return { ...rest, view: resolveTarget, storeOp: 'store' };
    });
    return call({ ...pass, colorAttachments });
  });
  // The scene's draws of one frame, played back in place of every later one's: a list for each
  // pass and index buffer, since each draw reads a stretch of the index buffer it was made for.
  let recorded = new Map(), fixed = null, next = new Map(), indexBuffer = null;
  const buffers = new Map();
  wrap('GPURenderPassEncoder', 'setIndexBuffer', (call, buffer, ...rest) => {
    if (!buffers.has(buffer)) buffers.set(buffer, buffers.size);
    indexBuffer = `${drawingPass}/${buffers.get(buffer)}`;
    call(buffer, ...rest);
  });
  const seen = new Set();
  wrap('GPURenderPassEncoder', 'drawIndexed', (call, ...args) => {
    count('draws');
    if (!seen.has(args.join())) { seen.add(args.join()); count('newDraws'); }
    if (way === 'nothing' || (way === 'no-shadow-map' && drawingPass === 'sun shadow map')) return;
    if (way === 'same-draws' && drawingPass !== 'interface') {
      if (!fixed) {
        recorded.set(indexBuffer, [...(recorded.get(indexBuffer) ?? []), args]);
      } else {
        const at = next.get(indexBuffer) ?? 0;
        args = fixed.get(indexBuffer)?.[at];
        next.set(indexBuffer, at + 1);
        if (!args) return;
      }
    }
    call(...args);
  });
  wrap('GPURenderPassEncoder', 'draw', (call, ...args) => { if (way !== 'nothing') call(...args); });
  const uploads = (call, bytes, ...args) => {
    count('uploads'); count('uploadedBytes', bytes);
    if (way !== 'no-uploads' || frame < 120) call(...args);
  };
  wrap('GPUQueue', 'writeBuffer', (call, ...args) => uploads(call, args[4] ?? args[2].byteLength, ...args));
  wrap('GPUQueue', 'writeTexture', (call, ...args) => uploads(call, args[1].byteLength, ...args));

  if (way === 'blit') {
    // The frame is an sRGB texture and the canvas a plain one, so the shader encodes the colors.
    const SHADER = `
      @group(0) @binding(0) var picture: texture_2d<f32>;
      @vertex fn corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
        return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
      }
      @fragment fn show(@builtin(position) at: vec4f) -> @location(0) vec4f {
        let linear = textureLoad(picture, vec2u(at.xy), 0).rgb;
        return vec4f(select(1.055 * pow(linear, vec3f(1.0 / 2.4)) - 0.055, linear * 12.92, linear <= vec3f(0.0031308)), 1.0);
      }`;
    let device = null, pipeline = null;
    const bindings = new WeakMap();
    wrap('GPUDevice', 'createTexture', function (call, texture) {
      device = this;
      return call(texture.label === 'frame staging' ? { ...texture, usage: texture.usage | GPUTextureUsage.TEXTURE_BINDING } : texture);
    });
    wrap('GPUCanvasContext', 'configure', (call, config) => call({ ...config, usage: GPUTextureUsage.RENDER_ATTACHMENT }));
    wrap('GPUCommandEncoder', 'copyTextureToTexture', function (call, from, to) {
      if (!pipeline) {
        const module = device.createShaderModule({ code: SHADER });
        pipeline = device.createRenderPipeline({
          layout: 'auto',
          vertex: { module, entryPoint: 'corner' },
          fragment: { module, entryPoint: 'show', targets: [{ format: to.texture.format }] },
        });
      }
      if (!bindings.has(from.texture)) {
        bindings.set(from.texture, device.createBindGroup({
          layout: pipeline.getBindGroupLayout(0),
          entries: [{ binding: 0, resource: from.texture.createView() }],
        }));
      }
      const pass = this.beginRenderPass({ colorAttachments: [{ view: to.texture.createView(), loadOp: 'clear', storeOp: 'store' }] });
      pass.setPipeline(pipeline);
      pass.setBindGroup(0, bindings.get(from.texture));
      pass.draw(3);
      pass.end();
    });
  }

  const nextFrame = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (callback) => nextFrame(function run(at) {
    if (way === 'one-at-a-time' && inFlight > 0) return nextFrame(run);
    frame += 1;
    recorded = new Map();
    next = new Map();
    const began = performance.now();
    callback(at);
    const ended = performance.now();
    if (frame === 120) fixed = recorded;
    frames.push([at, ended - began]);
    if (queue) {
      const into = done;
      inFlight += 1;
      queue.onSubmittedWorkDone().then(() => { inFlight -= 1; into.push(performance.now() - ended); });
    }
  });

  const wait = (ms) => new Promise((resolve) => { setTimeout(resolve, ms); });
  const round = (value) => Math.round(value * 10) / 10;
  const spread = (values) => {
    const sorted = [...values].sort((a, b) => a - b);
    const at = (share) => round(sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))] ?? 0);
    return { half: at(0.5), most: at(0.9), nearlyAll: at(0.99), worst: at(1) };
  };
  const measure = async (ms) => {
    frames = []; done = []; counts = {};
    await wait(ms);
    const between = frames.slice(1).map(([at], i) => at - frames[i][0]);
    const perFrame = Object.fromEntries(Object.entries(counts).map(([what, total]) => [what, round(total / frames.length)]));
    return {
      framesASecond: round((frames.length * 1000) / ms),
      late: round((between.filter((gap) => gap > 25).length * 100) / Math.max(1, between.length)),
      between: spread(between), pageWork: spread(frames.map(([, worked]) => worked)), cardDone: spread(done), perFrame,
    };
  };

  const show = () => {
    const panel = document.createElement('div');
    panel.style.cssText = 'position:fixed;inset:0;z-index:99999;overflow:auto;padding:24px;background:#14181c;color:#e8e6e0;font:16px/1.5 system-ui';
    const report = JSON.stringify({
      browser: navigator.userAgent, screen: [screen.width, screen.height], ratio: devicePixelRatio, results: state.results,
    });
    panel.innerHTML = `<h1 style="font-size:24px">Graphics check</h1>
      <p>Done. Copy the results and paste them where you were asked for them.</p>
      <p><button id="check-copy" style="font:inherit;padding:8px 16px">Copy the results</button></p>
      <table cellpadding="6" style="border-collapse:collapse;text-align:left"><thead><tr><th>Way of drawing</th>
      <th>Frames a second, still</th><th>Late</th><th>Frames a second, moving</th><th>Late</th></tr></thead><tbody></tbody></table>`;
    for (const { name: label, still, moving, failed } of state.results) {
      const row = panel.querySelector('tbody').insertRow();
      const cells = failed ? [label, 'did not run', '', '', ''] : [label, still.framesASecond, `${still.late}%`, moving.framesASecond, `${moving.late}%`];
      for (const cell of cells) row.insertCell().textContent = cell;
    }
    const button = panel.querySelector('#check-copy');
    button.onclick = async () => {
      try {
        await navigator.clipboard.writeText(report);
        button.textContent = 'Copied';
      } catch {
        // No leave to use the clipboard: show the text, selected, to copy by hand.
        const text = Object.assign(document.createElement('textarea'), { value: report, rows: 8 });
        text.style.width = '100%';
        button.after(text);
        text.select();
      }
    };
    document.body.append(panel);
  };

  addEventListener('DOMContentLoaded', async () => {
    const label = document.createElement('div');
    label.style.cssText = 'position:fixed;top:12px;left:50%;transform:translateX(-50%);z-index:99999;pointer-events:none;padding:8px 16px;background:#000c;color:#fff;font:16px system-ui';
    label.textContent = `Graphics check ${state.step + 1} of ${WAYS.length}: ${name}. Leave this tab in front.`;
    document.body.append(label);
    const result = { name, way: way ?? gpu };
    const started = performance.now();
    while (!(window.simEngineStats?.tick > 1) && performance.now() - started < START_MS) await wait(100);
    const stats = window.simEngineStats;
    if (!stats || stats.backend !== (gpu === 'webgl' ? 'webgl2' : 'webgpu')) {
      result.failed = stats ? `drew with ${stats.backend}` : 'never started';
    } else {
      await wait(SETTLE_MS);
      result.still = await measure(STILL_MS);
      // Then with the camera going left and right, a second each way, by the arrow keys.
      const key = (type, code) => canvas.dispatchEvent(new KeyboardEvent(type, { key: code, code, bubbles: true }));
      let turn = 0;
      const swing = () => {
        key('keyup', turn % 2 ? 'ArrowLeft' : 'ArrowRight');
        turn += 1;
        key('keydown', turn % 2 ? 'ArrowLeft' : 'ArrowRight');
      };
      swing();
      const swinging = setInterval(swing, 1000);
      result.moving = await measure(MOVING_MS);
      clearInterval(swinging);
      Object.assign(result, { adapter, picture: [canvas.width, canvas.height] });
    }
    Object.assign(result, { errors: errors.slice(0, 5), hidden: document.hidden });
    state.results.push(result);
    state.step += 1;
    if (state.step < WAYS.length) {
      sessionStorage.setItem(KEY, JSON.stringify(state));
      location.replace(`${location.pathname}${MATCH}${WAYS[state.step][0]}`);
    } else {
      sessionStorage.removeItem(KEY);
      show();
    }
  });
})();
