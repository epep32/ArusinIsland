const $ = id => document.getElementById(id);
const invoke = window.__TAURI__?.core?.invoke;
let KECIL = [200, 44]; const BESAR = [360, 240];
let buka = false, anim = null;

// Animasi ukuran jendela dari Rust supaya tengah-atas tetap jadi jangkar,
// area transparan tidak menghalangi klik aplikasi di bawahnya.
function ubahUkuran([w, h], halus = false) {
  if (!invoke) return;
  cancelAnimationFrame(anim);
  const dari = [innerWidth, innerHeight], mulai = performance.now();
  const langkah = t => {
    const p = Math.min(1, (t - mulai) / (halus ? 350 : 420)), c = 1.35;
    const e = halus ? 1 - Math.pow(1 - p, 3) : 1 + (c + 1) * Math.pow(p - 1, 3) + c * Math.pow(p - 1, 2);
    invoke('atur_ukuran', {
      lebar: Math.round(dari[0] + (w - dari[0]) * e),
      tinggi: Math.round(dari[1] + (h - dari[1]) * e),
    }).catch(() => {});
    if (p < 1) anim = requestAnimationFrame(langkah);
  };
  anim = requestAnimationFrame(langkah);
}
function setBuka(nilai) {
  buka = nilai;
  document.body.classList.toggle('buka', buka);
  ubahUkuran(buka ? BESAR : KECIL);
}

let tekan = null;
$('kecil').addEventListener('pointerdown', e => { tekan = [e.screenX, e.screenY]; });
$('kecil').addEventListener('pointermove', e => {
  if (tekan && Math.hypot(e.screenX - tekan[0], e.screenY - tekan[1]) > 6) {
    tekan = null;
    invoke?.('mulai_drag').catch(() => {});
  }
});
$('kecil').addEventListener('pointerup', () => { if (tekan) { tekan = null; setBuka(true); } });
$('kepala').addEventListener('pointerdown', e => {
  if (!e.target.closest('button')) invoke?.('mulai_drag').catch(() => {});
});
$('tutupPanel').onclick = () => setBuka(false);
$('sembunyi').onclick = () => invoke?.('sembunyi').catch(() => {});

function jam() {
  const d = new Date(), hh = String(d.getHours()).padStart(2, '0'), mm = String(d.getMinutes()).padStart(2, '0');
  $('jamKecil').textContent = `${hh}:${mm}`;
  $('jamBesar').textContent = `${hh}:${mm}`;
  $('tanggal').textContent = d.toLocaleDateString('id-ID', { weekday: 'long', day: 'numeric', month: 'short' });
}
jam(); setInterval(jam, 1000);

$('catatan').value = localStorage.getItem('arusin-island-catatan') || '';
$('catatan').addEventListener('input', e => localStorage.setItem('arusin-island-catatan', e.target.value));

const DURASI = 25 * 60;
let sisa = DURASI, jalan = false, timer = null;
function tampilPomo() {
  const teks = `${String(Math.floor(sisa / 60)).padStart(2, '0')}:${String(sisa % 60).padStart(2, '0')}`;
  $('pomo').textContent = teks;
  $('pomoKecil').textContent = teks;
  $('pomoKecil').hidden = !jalan && sisa === DURASI;
  $('pomoMulai').textContent = jalan ? 'Jeda' : (sisa < DURASI ? 'Lanjut' : 'Mulai');
}
$('pomoMulai').onclick = () => {
  jalan = !jalan;
  clearInterval(timer);
  if (jalan) timer = setInterval(() => {
    if (--sisa <= 0) { sisa = 0; jalan = false; clearInterval(timer); setBuka(true); pilihTab('fokus'); }
    tampilPomo();
  }, 1000);
  tampilPomo();
};
$('pomoReset').onclick = () => { jalan = false; clearInterval(timer); sisa = DURASI; tampilPomo(); };
tampilPomo();


// Lirik sinkron: info lagu dari SMTC lewat Rust, lirik dari LRCLIB.
let media = null, mediaPada = 0, kunciLagu = '', lirik = null;
const cacheLirik = new Map();

function parseLrc(teks) {
  const baris = [];
  for (const line of teks.split('\n')) {
    const cap = [...line.matchAll(/\[(\d+):(\d+(?:\.\d+)?)\]/g)];
    if (!cap.length) continue;
    const isi = line.replace(/\[[^\]]*\]/g, '').trim();
    for (const m of cap) baris.push([+m[1] * 60 + +m[2], isi]);
  }
  return baris.sort((a, b) => a[0] - b[0]);
}

async function ambilLirik(m, kunci) {
  if (cacheLirik.has(kunci)) { lirik = cacheLirik.get(kunci); return; }
  lirik = null;
  try {
    const q = new URLSearchParams({ artist_name: m.artis, track_name: m.judul, album_name: m.album, duration: Math.round(m.durasi) });
    const r = await fetch('https://lrclib.net/api/get?' + q);
    const data = r.ok ? await r.json() : null;
    const hasil = data?.syncedLyrics ? parseLrc(data.syncedLyrics) : [];
    cacheLirik.set(kunci, hasil);
    if (kunci === kunciLagu) lirik = hasil;
  } catch { cacheLirik.set(kunci, []); if (kunci === kunciLagu) lirik = []; }
}

function posisiKini() {
  if (!media) return 0;
  const maju = media.main ? (performance.now() - mediaPada) / 1000 : 0;
  return Math.min(media.posisi + maju, media.durasi || Infinity);
}

// Lebar notch kecil mengikuti panjang baris lirik aktif: diukur pakai canvas,
// memanjang sampai 720px; kalau masih kepanjangan font menyusut (min 11px)
// supaya lirik tampil full satu baris, tidak kepotong titik-titik.
const ukurCtx = document.createElement('canvas').getContext('2d');
const FONT_DASAR = 14, FONT_MIN = 11, LEBAR_MIN = 200, LEBAR_MAKS = 720;
function ukurNotch(teks) {
  if (!teks) return [LEBAR_MIN, FONT_DASAR];
  const gaya = getComputedStyle($('laguKecil'));
  ukurCtx.font = `${gaya.fontWeight} ${FONT_DASAR}px ${gaya.fontFamily}`;
  const teksLebar = ukurCtx.measureText(teks).width;
  let overhead = 104; // padding 40 + titik 8 + eq ~20 + gap 30 + margin aman
  if (!$('pomoKecil').hidden) overhead += 58;
  if (teksLebar + overhead <= LEBAR_MAKS) {
    return [Math.round(Math.max(LEBAR_MIN, teksLebar + overhead)), FONT_DASAR];
  }
  const font = Math.max(FONT_MIN, FONT_DASAR * (LEBAR_MAKS - overhead) / teksLebar);
  const lebar = Math.min(LEBAR_MAKS, teksLebar * font / FONT_DASAR + overhead);
  return [Math.round(lebar), Math.round(font * 10) / 10];
}
let fontKecil = FONT_DASAR;
function sesuaikanLebar(teks) {
  const [lebar, font] = ukurNotch(teks);
  if (Math.abs(font - fontKecil) >= 0.5) {
    fontKecil = font;
    $('laguKecil').style.fontSize = font + 'px';
  }
  if (Math.abs(KECIL[0] - lebar) > 2) { KECIL = [lebar, 44]; if (!buka) ubahUkuran(KECIL, true); }
}

function tampilMusik() {
  const ada = !!(media && media.judul);
  $('musik').hidden = !ada;
  $('musikKosong').hidden = ada;
  $('laguKecil').hidden = !ada;
  $('jamKecil').hidden = ada;
  document.body.classList.toggle('main', !!(ada && media.main));
  if (!ada) { sesuaikanLebar(''); return; }
  $('judulLagu').textContent = media.judul;
  $('artisLagu').textContent = media.artis;
  $('musikToggle').textContent = media.main ? '⏸' : '▶';
  $('musikToggle').disabled = !media.bisa_toggle;
  $('musikNext').disabled = !media.bisa_next;
  $('musikPrev').disabled = !media.bisa_prev;
  let aktif = '', berikut = '';
  if (lirik?.length) {
    const pos = posisiKini();
    let i = lirik.findLastIndex(([t]) => t <= pos);
    if (i >= 0) aktif = lirik[i][1];
    berikut = lirik[i + 1]?.[1] || '';
  }
  $('lirikAktif').textContent = aktif || media.judul;
  $('lirikBerikut').textContent = berikut;
  $('laguKecil').textContent = aktif || media.judul;
  sesuaikanLebar(aktif || media.judul);
  $('progresIsi').style.width = (media.durasi ? Math.min(100, posisiKini() / media.durasi * 100) : 0) + '%';
}

async function pollMedia() {
  try {
    const m = await invoke?.('media_now');
    media = m?.judul ? m : null;
    mediaPada = performance.now();
    const kunci = media ? `${media.judul}|${media.artis}|${Math.round(media.durasi)}` : '';
    if (kunci !== kunciLagu) {
      kunciLagu = kunci;
      lirik = null;
      if (media) ambilLirik(media, kunci);
    }
  } catch { media = null; }
  tampilMusik();
}
pollMedia();
setInterval(pollMedia, 1000);
setInterval(tampilMusik, 250);

for (const [id, aksi] of [['musikToggle', 'toggle'], ['musikNext', 'next'], ['musikPrev', 'prev']]) {
  $(id).onclick = async () => { await invoke?.('media_control', { aksi }).catch(() => {}); setTimeout(pollMedia, 300); };
}


// Tab widget di panel.
function pilihTab(nama) {
  document.querySelectorAll('#tabs button').forEach(b => b.classList.toggle('aktif', b.dataset.tab === nama));
  document.querySelectorAll('.tab').forEach(t => t.classList.toggle('aktif', t.id === 'tab-' + nama));
}
document.querySelectorAll('#tabs button').forEach(b => b.onclick = () => pilihTab(b.dataset.tab));
