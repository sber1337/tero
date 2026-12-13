// A slow, continuously beating chord. A filtered noise bed swells as the camera moves.
export function ambience() {
  const ctx = new AudioContext()
  const master = ctx.createGain()
  master.gain.value = 0
  master.connect(ctx.destination)
  const wash = ctx.createBiquadFilter()
  wash.frequency.value = 310
  wash.Q.value = 0.4
  wash.connect(master)
  for (const [i, hz] of [
    55, 82.41, 110, 110.21, 164.81, 220, 246.94, 329.63, 369.99, 493.88,
  ].entries()) {
    const wave = ctx.createOscillator(),
      breath = ctx.createOscillator()
    const amp = ctx.createGain(),
      mod = ctx.createGain(),
      panner = ctx.createStereoPanner()
    wave.frequency.value = hz
    wave.type = i === 0 ? 'triangle' : 'sine'
    breath.frequency.value = 0.021 + i * 0.0061
    amp.gain.value = 0.088 / (1 + i * 0.36)
    mod.gain.value = amp.gain.value * 0.94
    panner.pan.value = Math.sin(i * 37) * 0.68
    breath.connect(mod).connect(amp.gain)
    wave.connect(amp).connect(panner).connect(wash)
    wave.start()
    breath.start()
  }
  const buffer = ctx.createBuffer(1, ctx.sampleRate * 3, ctx.sampleRate)
  const data = buffer.getChannelData(0)
  for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1
  const wind = ctx.createBufferSource(),
    noise = ctx.createGain()
  wind.buffer = buffer
  wind.loop = true
  noise.gain.value = 0.06
  wind.connect(noise).connect(wash)
  wind.start()
  let timeout
  return {
    toggle(on) {
      clearTimeout(timeout)
      if (on) ctx.resume()
      master.gain.setTargetAtTime(on ? 0.76 : 0, ctx.currentTime, 0.25)
      if (!on) timeout = setTimeout(() => ctx.suspend(), 1100)
    },
    motion(speed) {
      wash.frequency.setTargetAtTime(340 + Math.min(800, Math.abs(speed) * 290), ctx.currentTime, 0.32)
      noise.gain.setTargetAtTime(0.055 + Math.min(0.5, Math.abs(speed) * 0.17), ctx.currentTime, 0.29)
    },
  }
}
