const $ = id => document.getElementById(id);
const invoke = window.__TAURI__?.core?.invoke;
const dengar = window.__TAURI__?.event?.listen;

// ---- Setting (tersimpan lokal, langsung berlaku) ----
const setting = Object.assign(
  { mode: 'minimal', ukuran: 'kecil', warna: '#2dd4bf', opacity: 100, hover: true, autostart: false,
    tampilBaterai: true, tampilLirik: true, tampilEq: true, seekLirik: true,
    todoSembunyiBeres: false, pomoMenit: 25, pomoDiNotch: true, targetMinum: 2000, shelfKlikBuka: true },
  JSON.parse(localStorage.getItem('arusin-island-setting') || '{}'),
);
function simpanSetting() { localStorage.setItem('arusin-island-setting', JSON.stringify(setting)); }
const TINGGI_KECIL = () => setting.ukuran === 'sedang' ? 52 : 44;
const UKURAN_PANEL = () => setting.ukuran === 'sedang' ? [520, 380] : [440, 340];
let KECIL = [200, TINGGI_KECIL()];
let buka = false, anim = null;

function terapkanSetting() {
  document.documentElement.style.setProperty('--aksen', setting.warna);
  document.documentElement.style.setProperty('--bg', `rgba(0,0,0,${setting.opacity / 100})`);
  document.body.classList.toggle('mascot', setting.mode === 'mascot');
  $('mascot').hidden = setting.mode !== 'mascot';
  document.querySelectorAll('.seg[data-set]').forEach(seg => {
    seg.querySelectorAll('button').forEach(b =>
      b.classList.toggle('aktif', b.dataset.nilai === String(setting[seg.dataset.set])));
  });
  document.querySelectorAll('.saklar[data-set]').forEach(sw => {
    const kunci = sw.dataset.set;
    sw.classList.toggle('nyala', kunci === 'mascot' ? setting.mode === 'mascot' : !!setting[kunci]);
  });
  $('setOpacity').value = setting.opacity;
  $('setAutostart').classList.toggle('nyala', setting.autostart);
  document.body.classList.toggle('tanpaEq', !setting.tampilEq);
  if (!setting.tampilBaterai) { $('bateraiKecil').hidden = true; $('bateraiPanel').hidden = true; }
  else pollBaterai();
  KECIL = [KECIL[0], TINGGI_KECIL()];
  if (invoke) ubahUkuran(buka ? UKURAN_PANEL() : KECIL, true);
}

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
  ubahUkuran(buka ? UKURAN_PANEL() : KECIL);
}

// ---- Buka/tutup: klik, drag, hover ----
let tekan = null, timerHover = null, tahanHover = false;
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
$('tutupPanel').onclick = () => { tahanHover = true; setBuka(false); };
$('sembunyi').onclick = () => invoke?.('sembunyi').catch(() => {});
$('island').addEventListener('mouseenter', () => {
  clearTimeout(timerHover);
  if (setting.hover && !buka && !tahanHover) timerHover = setTimeout(() => setBuka(true), 250);
});
$('island').addEventListener('mouseleave', () => {
  tahanHover = false;
  clearTimeout(timerHover);
  if (setting.hover && buka) timerHover = setTimeout(() => setBuka(false), 600);
});

// ---- Jam, tanggal, baterai ----
function jam() {
  const d = new Date(), hh = String(d.getHours()).padStart(2, '0'), mm = String(d.getMinutes()).padStart(2, '0');
  $('jamKecil').textContent = `${hh}:${mm}`;
  $('jamBesar').textContent = `${hh}:${mm}`;
  $('tanggal').textContent = d.toLocaleDateString('id-ID', { weekday: 'long', day: 'numeric', month: 'short' });
}
jam(); setInterval(jam, 1000);

async function pollBaterai() {
  try {
    const b = await invoke?.('baterai');
    const teks = b ? `${b.cas ? '⚡' : ''}${b.persen}%` : '';
    for (const id of ['bateraiKecil', 'bateraiPanel']) {
      $(id).textContent = teks;
      $(id).hidden = !b || !setting.tampilBaterai;
    }
  } catch { /* bukan Windows / ga ada baterai */ }
}
pollBaterai(); setInterval(pollBaterai, 30000);

// ---- Tab widget ----
function pilihTab(nama) {
  document.querySelectorAll('#tabs button').forEach(b => b.classList.toggle('aktif', b.dataset.tab === nama));
  document.querySelectorAll('.tab').forEach(t => t.classList.toggle('aktif', t.id === 'tab-' + nama));
  const tombol = document.querySelector(`#tabs button[data-tab="${nama}"]`);
  tombol?.scrollIntoView({ inline: 'nearest', block: 'nearest' });
}
document.querySelectorAll('#tabs button').forEach(b => b.onclick = () => pilihTab(b.dataset.tab));

// ---- Catatan ----
$('catatan').value = localStorage.getItem('arusin-island-catatan') || '';
$('catatan').addEventListener('input', e => localStorage.setItem('arusin-island-catatan', e.target.value));

// ---- Pomodoro ----
let DURASI = setting.pomoMenit * 60;
let sisa = DURASI, jalan = false, timer = null;
function tampilPomo() {
  const teks = `${String(Math.floor(sisa / 60)).padStart(2, '0')}:${String(sisa % 60).padStart(2, '0')}`;
  $('pomo').textContent = teks;
  $('pomoKecil').textContent = teks;
  $('pomoKecil').hidden = (!jalan && sisa === DURASI) || !setting.pomoDiNotch;
  $('ringIsi').style.strokeDashoffset = 339.3 * (1 - sisa / DURASI);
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

// ---- Minum: tracker gelas, reset harian ----
let minum = JSON.parse(localStorage.getItem('arusin-island-minum') || 'null') || { tanggal: '', ml: 0, target: setting.targetMinum };
function tampilMinum() {
  const hariIni = new Date().toDateString();
  if (minum.tanggal !== hariIni) { minum.tanggal = hariIni; minum.ml = 0; }
  localStorage.setItem('arusin-island-minum', JSON.stringify(minum));
  $('minumTotal').textContent = `${minum.ml} ml`;
  $('minumIsi').style.width = Math.min(100, minum.ml / minum.target * 100) + '%';
  $('minumTarget').textContent = `${minum.target} ml`;
  const gelas = (minum.ml / 250).toFixed(minum.ml % 250 ? 1 : 0);
  $('minumInfo').textContent = minum.ml >= minum.target
    ? `target tercapai, ${gelas} gelas`
    : `${gelas} gelas, kurang ${minum.target - minum.ml} ml lagi`;
}
$('minumTambah').onclick = () => { minum.ml += 250; tampilMinum(); };
$('minumKurang').onclick = () => { minum.ml = Math.max(0, minum.ml - 250); tampilMinum(); };
$('minumReset').onclick = () => { minum.ml = 0; tampilMinum(); };
$('targetTambah').onclick = () => { minum.target = Math.min(5000, minum.target + 250); tampilMinum(); };
$('targetKurang').onclick = () => { minum.target = Math.max(250, minum.target - 250); tampilMinum(); };
tampilMinum();

// ---- Todo ----
let todo = JSON.parse(localStorage.getItem('arusin-island-todo') || '[]');
function tampilTodo() {
  localStorage.setItem('arusin-island-todo', JSON.stringify(todo));
  $('todoKosong').hidden = todo.length > 0;
  $('todoDaftar').innerHTML = '';
  todo.forEach((t, i) => {
    if (setting.todoSembunyiBeres && t.beres) return;
    const li = document.createElement('li');
    if (t.beres) li.className = 'beres';
    const cek = document.createElement('input');
    cek.type = 'checkbox'; cek.checked = t.beres;
    cek.onchange = () => { t.beres = cek.checked; tampilTodo(); };
    const span = document.createElement('span');
    span.textContent = t.teks;
    const hapus = document.createElement('button');
    hapus.className = 'hapus'; hapus.textContent = '×'; hapus.title = 'Hapus';
    hapus.onclick = () => { todo.splice(i, 1); tampilTodo(); };
    li.append(cek, span, hapus);
    $('todoDaftar').append(li);
  });
}
$('todoForm').onsubmit = e => {
  e.preventDefault();
  const teks = $('todoInput').value.trim();
  if (!teks) return;
  todo.push({ teks, beres: false });
  $('todoInput').value = '';
  tampilTodo();
};
tampilTodo();

// ---- Shelf: titip file lewat drag-drop Tauri ----
let shelf = JSON.parse(localStorage.getItem('arusin-island-shelf') || '[]');
function tampilShelf() {
  localStorage.setItem('arusin-island-shelf', JSON.stringify(shelf));
  $('shelfKosong').hidden = shelf.length > 0;
  $('shelfDaftar').innerHTML = '';
  shelf.forEach((jalur, i) => {
    const li = document.createElement('li');
    li.title = jalur;
    const nama = document.createElement('span');
    nama.className = 'nama';
    nama.textContent = jalur.split(/[\\/]/).pop();
    const asal = document.createElement('span');
    asal.className = 'jalur';
    asal.textContent = jalur;
    const hapus = document.createElement('button');
    hapus.className = 'hapus'; hapus.textContent = '×'; hapus.title = 'Buang dari shelf';
    hapus.onclick = e => { e.stopPropagation(); shelf.splice(i, 1); tampilShelf(); };
    li.onclick = () => { if (setting.shelfKlikBuka) invoke?.('buka_file', { jalur }).catch(() => {}); };
    li.append(nama, asal, hapus);
    $('shelfDaftar').append(li);
  });
}
function tambahShelf(jalurBaru) {
  for (const j of jalurBaru) if (j && !shelf.includes(j)) shelf.push(j);
  tampilShelf();
}
tampilShelf();
dengar?.('tauri://drag-enter', () => {
  document.body.classList.add('seretan');
  if (!buka) { setBuka(true); pilihTab('shelf'); }
});
dengar?.('tauri://drag-leave', () => document.body.classList.remove('seretan'));
dengar?.('tauri://drag-drop', e => {
  document.body.classList.remove('seretan');
  tambahShelf(e.payload?.paths || []);
});

// ---- Setting UI: sidebar kategori + toggle ----
document.querySelectorAll('#setSidebar button').forEach(b => b.onclick = () => {
  document.querySelectorAll('#setSidebar button').forEach(x => x.classList.toggle('aktif', x === b));
  document.querySelectorAll('.kat').forEach(k => k.classList.toggle('aktif', k.id === 'kat-' + b.dataset.kat));
});
document.querySelectorAll('.seg[data-set]').forEach(seg => {
  seg.querySelectorAll('button').forEach(b => b.onclick = () => {
    const kunci = seg.dataset.set;
    setting[kunci] = isNaN(+b.dataset.nilai) || b.dataset.nilai.startsWith('#') ? b.dataset.nilai : +b.dataset.nilai;
    if (kunci === 'pomoMenit' && !jalan) { DURASI = setting.pomoMenit * 60; sisa = DURASI; tampilPomo(); }
    if (kunci === 'targetMinum') { minum.target = setting.targetMinum; tampilMinum(); }
    simpanSetting(); terapkanSetting();
  });
});
document.querySelectorAll('.saklar[data-set]').forEach(sw => sw.onclick = () => {
  const kunci = sw.dataset.set;
  if (kunci === 'mascot') setting.mode = setting.mode === 'mascot' ? 'minimal' : 'mascot';
  else setting[kunci] = !setting[kunci];
  simpanSetting(); terapkanSetting();
  if (kunci === 'todoSembunyiBeres') tampilTodo();
  if (kunci === 'pomoDiNotch') tampilPomo();
});
$('shelfBersih').onclick = () => { shelf = []; tampilShelf(); };
$('setOpacity').oninput = e => { setting.opacity = +e.target.value; simpanSetting(); terapkanSetting(); };
$('setAutostart').onclick = async () => {
  const mau = !setting.autostart;
  try {
    const hasil = await invoke?.('autostart_atur', { aktif: mau });
    setting.autostart = hasil ?? mau;
  } catch { setting.autostart = mau; }
  simpanSetting(); terapkanSetting();
};
invoke?.('autostart_status').then(aktif => {
  if (typeof aktif === 'boolean' && aktif !== setting.autostart) {
    setting.autostart = aktif; simpanSetting(); terapkanSetting();
  }
}).catch(() => {});
dengar?.('tray-mode', e => { setting.mode = e.payload; simpanSetting(); terapkanSetting(); });
dengar?.('tray-setting', () => { setBuka(true); pilihTab('setting'); });
terapkanSetting();

// ---- Lirik sinkron: info lagu dari SMTC lewat Rust, lirik dari LRCLIB ----
let media = null, mediaPada = 0, kunciLagu = '', lirik = null, indeksAktif = -2;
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
  if (cacheLirik.has(kunci)) { lirik = cacheLirik.get(kunci); gambarDaftarLirik(); return; }
  lirik = null; gambarDaftarLirik();
  try {
    const q = new URLSearchParams({ artist_name: m.artis, track_name: m.judul, album_name: m.album, duration: Math.round(m.durasi) });
    const r = await fetch('https://lrclib.net/api/get?' + q);
    const data = r.ok ? await r.json() : null;
    const hasil = data?.syncedLyrics ? parseLrc(data.syncedLyrics) : [];
    cacheLirik.set(kunci, hasil);
    if (kunci === kunciLagu) { lirik = hasil; gambarDaftarLirik(); }
  } catch { cacheLirik.set(kunci, []); if (kunci === kunciLagu) { lirik = []; gambarDaftarLirik(); } }
}

function gambarDaftarLirik() {
  indeksAktif = -2;
  const wadah = $('daftarLirik');
  wadah.innerHTML = '';
  const ada = !!(lirik?.length);
  $('lirikKosong').hidden = ada;
  if (!ada) return;
  lirik.forEach(([t, isi], i) => {
    const p = document.createElement('p');
    p.textContent = isi || '♪';
    if (!isi) p.className = 'kosong';
    p.title = media?.bisa_seek ? 'Klik buat lompat ke sini' : '';
    p.onclick = async () => {
      if (!media?.bisa_seek || !setting.seekLirik) return;
      await invoke?.('media_seek', { detik: t }).catch(() => {});
      setTimeout(pollMedia, 300);
    };
    wadah.append(p);
  });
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
  let overhead = 104; // padding 40 + titik/mascot + eq ~20 + gap 30 + margin aman
  if (setting.mode === 'mascot') overhead += 14;
  if (!$('pomoKecil').hidden) overhead += 58;
  if (!$('bateraiKecil').hidden) overhead += 48;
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
  if (Math.abs(KECIL[0] - lebar) > 2) { KECIL = [lebar, TINGGI_KECIL()]; if (!buka) ubahUkuran(KECIL, true); }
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
  let aktif = '', berikut = '', i = -1;
  if (lirik?.length) {
    const pos = posisiKini();
    i = lirik.findLastIndex(([t]) => t <= pos);
    if (i >= 0) aktif = lirik[i][1];
    berikut = lirik[i + 1]?.[1] || '';
  }
  if (i !== indeksAktif) {
    indeksAktif = i;
    const baris = $('daftarLirik').children;
    for (let j = 0; j < baris.length; j++) baris[j].classList.toggle('aktif', j === i);
    if (buka && $('tab-lirik').classList.contains('aktif') && baris[i]) {
      baris[i].scrollIntoView({ block: 'center', behavior: 'smooth' });
    }
  }
  $('lirikAktif').textContent = aktif || media.judul;
  $('lirikBerikut').textContent = berikut;
  const teksNotch = setting.tampilLirik ? (aktif || media.judul) : media.judul;
  $('laguKecil').textContent = teksNotch;
  sesuaikanLebar(teksNotch);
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
      lirik = null; gambarDaftarLirik();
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
