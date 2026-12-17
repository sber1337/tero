import belt from './belt.vert?raw'
import stones from './belt.frag?raw'
import sky from './sky.frag?raw'
import body from './body.frag?raw'
import stars from './stars.vert?raw'
import spark from './stars.frag?raw'

const triangle = `#version 300 es
void main(){
  vec2 p=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);
  gl_Position=vec4(p,0.,1.);
}`
const colors = {
  moon: [0.55, 0.73, 1],
  mars: [1, 0.34, 0.105],
  saturn: [1, 0.79, 0.53],
  earth: [0.19, 0.53, 1],
  jupiter: [1, 0.61, 0.37],
  neptune: [0.18, 0.53, 1],
}
const names = ['sky', 'mars', 'moon', 'earth', 'saturn', 'jupiter', 'neptune']
const clamp = (x) => Math.max(0, Math.min(1, x))
const smooth = (x) => clamp(x) ** 2 * (3 - 2 * clamp(x))

function program(gl, vert, frag) {
  const p = gl.createProgram()
  for (const [type, src] of [
    [gl.VERTEX_SHADER, vert],
    [gl.FRAGMENT_SHADER, frag],
  ]) {
    const s = gl.createShader(type)
    gl.shaderSource(s, src)
    gl.compileShader(s)
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s))
    gl.attachShader(p, s)
    gl.deleteShader(s)
  }
  gl.linkProgram(p)
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p))
  const locations = {}
  return (uniforms) => {
    gl.useProgram(p)
    for (const [key, value] of Object.entries(uniforms)) {
      const loc = (locations[key] ??= gl.getUniformLocation(p, key))
      if (Array.isArray(value)) gl['uniform' + value.length + 'fv'](loc, value)
      else if (['kind', 'sky', 'surface', 'relief'].includes(key)) gl.uniform1i(loc, value)
      else gl.uniform1f(loc, value)
    }
  }
}

async function texture(gl, name, i) {
  const img = new Image()
  const small = i < 3 && (innerWidth <= 820 || navigator.connection?.saveData)
  img.src = './space/' + name + (small ? '-small' : '') + '.webp'
  await img.decode()
  const t = gl.createTexture()
  gl.activeTexture(gl.TEXTURE0 + i)
  gl.bindTexture(gl.TEXTURE_2D, t)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
  let source = img
  const max = gl.getParameter(gl.MAX_TEXTURE_SIZE)
  if (img.width > max) {
    source = document.createElement('canvas')
    source.width = max
    source.height = max / 2
    source.getContext('2d').drawImage(img, 0, 0, max, max / 2)
  }
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.MIRRORED_REPEAT)
  gl.generateMipmap(gl.TEXTURE_2D)
}

export async function makeSpace(canvas, invalidate) {
  const gl = canvas.getContext('webgl2', {
    alpha: false,
    antialias: false,
    depth: false,
    powerPreference: 'high-performance',
  })
  if (!gl) return
  const background = program(gl, triangle, sky)
  const debris = program(gl, belt, stones)
  const points = program(gl, stars, spark)
  const sphere = program(gl, triangle, body)
  const available = new Set()
  await Promise.all(names.slice(0, 3).map((name, i) => texture(gl, name, i)))
  names.slice(3).forEach(async (name, j) => {
    try {
      await texture(gl, name, j + 3)
      available.add(name)
      invalidate()
    } catch {
      /* The lunar relief map remains available for an offline pass. */
    }
  })
  let lastWidth = 0,
    lastHeight = 0
  gl.enable(gl.BLEND)
  return function render(z, time, speed, pan) {
    const W = canvas.clientWidth,
      H = canvas.clientHeight
    const a = W / H
    const mobile = a < 1
    if (W !== lastWidth || H !== lastHeight) {
      const scale = Math.min(devicePixelRatio, 2, Math.sqrt(2950000 / (W * H)))
      canvas.width = W * scale
      canvas.height = H * scale
      lastWidth = W
      lastHeight = H
      gl.viewport(0, 0, canvas.width, canvas.height)
    }
    const res = [canvas.width, canvas.height]
    gl.blendFunc(gl.ONE, gl.ZERO)
    background({ res, pan, z, sky: 0 })
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    gl.blendFunc(gl.ONE, gl.ONE)
    points({ res, pan, z, time, speed })
    gl.drawArrays(gl.TRIANGLES, 0, 6 * (mobile ? 14500 : 23500))

    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
    gl.enable(gl.SCISSOR_TEST)
    function planet(name, x, y, radius, light, tilt, turn, strength = 1, flare = 0) {
      if (strength < 0.001) return
      const kind = names.indexOf(name)
      const span = radius * (kind === 4 ? 2.3 : 1.55)
      const h = res[1]
      const center = [
        x * a + pan[0] * radius * 0.015,
        y - pan[1] * radius * 0.016 + Math.sin(0.19 * time + kind) * 0.004,
      ]
      if (
        !flare &&
        (center[0] + span < 0 || center[0] - span > a || center[1] + span < 0 || center[1] - span > 1)
      )
        return
      if (flare) gl.scissor(0, 0, ...res)
      else
        gl.scissor(
          (center[0] - span) * h,
          (1 - center[1] - span) * h,
          span * h * 2 + 2,
          span * h * 2 + 2,
        )
      sphere({
        res,
        center,
        radius,
        kind,
        tilt,
        turn: turn + time * 0.00066,
        light,
        flare,
        strength,
        tint: colors[name],
        relief: 2,
        surface: kind < 3 || available.has(name) ? kind : 2,
      })
      gl.drawArrays(gl.TRIANGLES, 0, 3)
    }
    // Project the flight path around each body. A near pass accelerates at the limb.
    const span = Math.min(a, 2.1)
    if (z < 0.93) {
      const fly = 1 / Math.max(0.18, 1 - z * 0.79)
      const moon = 1 / Math.max(0.22, 1 - z * 1.18)
      const sun = 1 - smooth((z - 0.25) / 0.68)
      planet(
        'moon',
        0.5 - 0.207 * fly,
        (mobile ? 0.68 : 0.746) + 0.13 * (fly - 1),
        0.012 * span * fly,
        [1, -0.38, -0.48],
        0.4,
        0.51 + z * 0.08,
        sun,
      )
      planet(
        'moon',
        0.5 - 0.316 * moon,
        (mobile ? 0.237 : 0.365) - 0.15 * (moon - 1),
        0.069 * span * moon,
        [1, 0.32, -0.57],
        -0.22,
        0.188 + z * 0.12,
        sun,
      )
      if (mobile)
        planet(
          'mars',
          0.5 + 0.91 * fly,
          0.79 + 0.23 * (fly - 1),
          0.748 * a * fly,
          [-0.84, -0.74, -0.84],
          0.22,
          0.58 + z * 0.12,
          sun,
          sun,
        )
      else {
        const radius = 0.49 * span * fly
        planet(
          'mars',
          0.5 + (0.215 + radius / a) * fly ** 0.57,
          0.718 + 0.17 * (fly - 1),
          radius,
          [-1, -0.425, -0.87],
          0.25,
          0.561 + z * 0.105,
          sun,
          sun,
        )
      }
    }
    const pass = (index, name, side, y, size, tilt, light, turn) => {
      const t = z - index
      if (t < -0.79 || t > 1.08) return
      const zoom = 1 / Math.max(0.18, 1 - t * 0.84)
      const strength = smooth((t + 0.79) * 1.96) * (1 - smooth((t - 0.35) * 1.45))
      const x = 0.5 + side * (mobile ? 0.355 : index === 1 ? 0.46 : 0.49) * zoom
      const dy = mobile ? 0.23 : y
      planet(
        name,
        x,
        0.5 + (dy - 0.5) * zoom,
        size * span * zoom,
        light,
        tilt + t * 0.13,
        turn + 0.075 * t,
        strength,
      )
    }
    pass(1, 'saturn', -1.09, 0.62, 0.207, -0.61, [0.83, -0.66, -0.83], 0.28)
    pass(2, 'earth', 1, 0.42, 0.38, 0.42, [-0.78, -0.47, -0.55], 0.65)
    pass(3, 'jupiter', -1, 0.64, 0.34, 0.32, [1, -0.28, -0.38], 0.71)
    pass(4, 'neptune', 1, 0.39, 0.39, -0.54, [-0.92, -0.31, -0.34], 0.72)
    pass(5, 'moon', -1, 0.5, 0.37, 0.45, [0.84, -0.46, -0.52], 0.28)
    pass(6, 'mars', 1, 0.46, 0.39, -0.2, [-1, -0.52, -0.72], 0.65)
    pass(7, 'saturn', -1, 0.39, 0.23, -0.46, [0.92, -0.19, -0.42], 0.36)
    pass(8, 'jupiter', 1, 0.55, 0.36, -0.18, [-0.8, -0.32, -0.6], 0.17)
    pass(9, 'neptune', -1, 0.6, 0.41, 0.3, [0.91, -0.44, -0.56], 0.3)
    pass(10, 'moon', 1, 0.46, 0.36, -0.4, [-0.8, -0.38, -0.35], 0.85)
    if (z > 9.85) {
      const t = clamp(z - 10)
      const radius = mobile ? 0.87 : Math.max(1.46, a * 0.95)
      planet(
        'earth',
        0.5,
        1.37 + radius - 0.65 * t,
        radius,
        [0.18, -1, -1.92],
        -0.12,
        0.414 + (z - 4) * 0.034,
        smooth(t),
        smooth(t) * 0.69,
      )
    }
    gl.disable(gl.SCISSOR_TEST)
    if (z < 0.85) {
      debris({ res, pan, z, time, relief: 2 })
      gl.drawArrays(gl.TRIANGLES, 0, 6 * 113)
    }
  }
}
