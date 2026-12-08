// Generates placeholder sound into media/: music.wav (100 BPM, Cmaj7-Am7-Fmaj7-G6, one chord per bar)
// and tick.wav (a soft UI click). Swap music.wav for a licensed track any time.
// Run from the project folder: node tools/make-placeholder-audio.mjs
import { execFileSync } from "node:child_process";

const BEAT = 0.6; // 100 BPM
const BAR = BEAT * 4;
const chords = [
  [130.81, 164.81, 196.0, 246.94],
  [110.0, 130.81, 164.81, 196.0],
  [87.31, 110.0, 130.81, 164.81],
  [98.0, 123.47, 146.83, 220.0],
];
const c = `floor(mod(t\\,${BAR * 4})/${BAR})`;
const tone = (k) =>
  `if(eq(${c}\\,0)\\,${chords[0][k]}\\,if(eq(${c}\\,1)\\,${chords[1][k]}\\,if(eq(${c}\\,2)\\,${chords[2][k]}\\,${chords[3][k]})))`;
const bt = `mod(t\\,${BEAT})`;
const k = `mod(floor(t/${BEAT})\\,4)`;
const arp = `if(eq(${k}\\,0)\\,${tone(0)}\\,if(eq(${k}\\,1)\\,${tone(2)}\\,if(eq(${k}\\,2)\\,${tone(1)}\\,${tone(3)})))`;
const env = `min(1\\,mod(t\\,${BAR})/0.5)*min(1\\,(${BAR}-mod(t\\,${BAR}))/0.5)`;

const channel = (det) => {
  const pad = [0, 1, 2, 3]
    .map((i) => `0.05*(sin(2*PI*${tone(i)}*t)+0.5*sin(2*PI*${tone(i)}*${det}*t))`)
    .join("+");
  const bass = `0.10*sin(PI*${tone(0)}*t)`;
  const pluck = `0.07*exp(-5*${bt})*(1-exp(-300*${bt}))*sin(4*PI*${arp}*t)`;
  return `${env}*(${pad}+${bass})+${pluck}`;
};

const run = (args) => execFileSync("ffmpeg", ["-y", "-loglevel", "error", ...args], { stdio: "inherit" });

run([
  "-f", "lavfi", "-i", `aevalsrc=${channel(1.004)}|${channel(0.996)}:s=48000:d=48`,
  "-af", "lowpass=f=3200,aecho=0.8:0.6:240|420:0.25|0.15,loudnorm=I=-14:TP=-2:LRA=7",
  "-ar", "48000", "media/music.wav",
]);
run([
  "-f", "lavfi", "-i", "aevalsrc=0.6*exp(-70*t)*(sin(2*PI*1400*t)+0.4*sin(2*PI*2800*t)):s=48000:d=0.15",
  "-ar", "48000", "media/tick.wav",
]);
console.log("wrote media/music.wav and media/tick.wav");
