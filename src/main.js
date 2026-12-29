const $ = id => document.getElementById(id);
const invoke = window.__TAURI__?.core?.invoke;
const dengar = window.__TAURI__?.event?.listen;

// ---- Setting (tersimpan lokal, langsung berlaku) ----
const setting = Object.assign(
  { mode: 'minimal', ukuran: 'kecil', warna: '#2dd4bf', opacity: 100, hover: true, autostart: false,
    tampilBaterai: true, tampilLirik: true, tampilEq: true, seekLirik: true,
    todoSembunyiBeres: false, pomoMenit: 25, pomoDiNotch: true, targetMinum: 2000, shelfKlikBuka: true,
    tampilPrivasi: true, hudVolume: true, cekUpdate: true, monitor: 0,
    terjemahLirik: false, transferHp: false, mcpBridge: false, sadarFullscreen: true },
  JSON.parse(localStorage.getItem('arusin-island-setting') || '{}'),
);
function simpanSetting() { localStorage.setItem('arusin-island-setting', JSON.stringify(setting)); }
const TINGGI_KECIL = () => setting.ukuran === 'sedang' ? 52 : 44;
const UKURAN_PANEL = () => setting.ukuran === 'sedang' ? [460, 270] : [380, 230];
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
  if (invoke) resizeSekali(buka ? UKURAN_PANEL() : KECIL);
}

// Buka/tutup: jendela di-resize SEKALI ke ukuran akhir, gerakannya
// animasi transform CSS (GPU). Dulu resize per frame lewat invoke ke Rust
// bikin animasi patah-patah karena tiap frame repaint jendela transparan.
let timerTutup = null;
function resizeSekali([w, h]) {
  invoke?.('atur_ukuran', { lebar: w, tinggi: h, monitor: setting.monitor }).catch(() => {});
}
// Lebar notch mengikuti lirik: tetap animasi, tapi invoke dibatasi ~30fps
// dan hanya kalau ukurannya benar-benar berubah.
function ubahUkuran([w, h], halus = false) {
  if (!invoke) return;
  if (!halus) { resizeSekali([w, h]); return; }
  cancelAnimationFrame(anim);
  const dari = [innerWidth, innerHeight], mulai = performance.now();
  let terakhir = 0, kirimTerakhir = '';
  const langkah = t => {
    const p = Math.min(1, (t - mulai) / 320);
    if (p < 1 && t - terakhir < 33) { anim = requestAnimationFrame(langkah); return; }
    terakhir = t;
    const e = 1 - Math.pow(1 - p, 3);
    const lebar = Math.round(dari[0] + (w - dari[0]) * e);
    const tinggi = Math.round(dari[1] + (h - dari[1]) * e);
    const kunci = lebar + 'x' + tinggi;
    if (kunci !== kirimTerakhir) { kirimTerakhir = kunci; resizeSekali([lebar, tinggi]); }
    if (p < 1) anim = requestAnimationFrame(langkah);
  };
  anim = requestAnimationFrame(langkah);
}
function setBuka(nilai) {
  clearTimeout(timerTutup);
  cancelAnimationFrame(anim);
  if (nilai) {
    buka = true;
    document.body.classList.remove('menutup');
    resizeSekali(UKURAN_PANEL());
    document.body.classList.add('buka');
  } else if (buka) {
    // Kecilkan pakai transform dulu, resize jendela sekali sesudahnya.
    document.body.classList.add('menutup');
    timerTutup = setTimeout(() => {
      buka = false;
      document.body.classList.remove('buka', 'menutup');
      resizeSekali(KECIL);
    }, 240);
  }
}
// ---- Buka/tutup: klik + hover. Posisi terkunci tengah atas layar,
// notch tidak bisa digeser/digerakkan dengan klik-drag. ----
let timerHover = null, tahanHover = false;
$('kecil').addEventListener('click', () => setBuka(!buka));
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
let jamTerakhir = '';
function jam() {
  const d = new Date(), hh = String(d.getHours()).padStart(2, '0'), mm = String(d.getMinutes()).padStart(2, '0');
  const teks = `${hh}:${mm}`;
  if (teks === jamTerakhir) return;
  jamTerakhir = teks;
  $('jamKecil').textContent = teks;
  $('jamBesar').textContent = teks;
  $('tanggal').textContent = d.toLocaleDateString('id-ID', { weekday: 'long', day: 'numeric', month: 'short' });
}
jam(); setInterval(jam, 5000);

function gambarBaterai(b) {
  const r = 9, keliling = 2 * Math.PI * r;
  const warna = !b.cas && b.persen <= 20 ? '#ff453a' : 'var(--aksen)';
  const petir = b.cas
    ? '<path d="M12.8 6.5 9.6 12h2l-1 5.5 3.8-5.9h-2.1z" fill="#f5f5f7"/>'
    : '';
  return `<svg class="ringBaterai" viewBox="0 0 24 24" aria-label="Baterai ${b.persen}%${b.cas ? ', dicas' : ''}">`
    + `<circle cx="12" cy="12" r="${r}" fill="none" stroke="#2c2c2e" stroke-width="2.4"/>`
    + `<circle cx="12" cy="12" r="${r}" fill="none" stroke="${warna}" stroke-width="2.4" stroke-linecap="round" stroke-dasharray="${keliling}" stroke-dashoffset="${keliling * (1 - b.persen / 100)}" transform="rotate(-90 12 12)"/>`
    + petir + `</svg><span>${b.persen}%</span>`;
}
async function pollBaterai() {
  try {
    const b = await invoke?.('baterai');
    if (b && !b.cas && b.persen <= 20 && !pollBaterai.sudahIngat) {
      pollBaterai.sudahIngat = true;
      tambahNotif('Baterai rendah', `${b.persen}%, colok cas`);
    }
    if (!b || b.cas || b.persen > 25) pollBaterai.sudahIngat = false;
    for (const id of ['bateraiKecil', 'bateraiPanel']) {
      if (b) $(id).innerHTML = gambarBaterai(b);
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

// ---- Notifikasi aplikasi sendiri + pengingat update ----
let notif = JSON.parse(localStorage.getItem('arusin-island-notif') || '[]');
function tampilNotif() {
  localStorage.setItem('arusin-island-notif', JSON.stringify(notif.slice(0, 30)));
  $('notifKosong').hidden = notif.length > 0;
  $('notifDaftar').innerHTML = '';
  for (const n of notif.slice(0, 30)) {
    const li = document.createElement('li');
    const b = document.createElement('b'); b.textContent = n.judul;
    const s = document.createElement('span'); s.textContent = n.isi;
    const w = document.createElement('small'); w.textContent = n.waktu;
    li.append(b, s, w); $('notifDaftar').append(li);
  }
}
function tambahNotif(judul, isi) {
  notif.unshift({ judul, isi, waktu: new Date().toLocaleTimeString('id-ID', { hour: '2-digit', minute: '2-digit' }) });
  tampilNotif();
}
$('notifBersih').onclick = () => { notif = []; tampilNotif(); };
tampilNotif();
const BUILD = 20;
async function cekUpdate() {
  if (!setting.cekUpdate) return;
  try {
    const r = await fetch('https://api.github.com/repos/epep32/ArusinIsland/releases?per_page=1');
    const [rilis] = r.ok ? await r.json() : [];
    const buildBaru = +(rilis?.tag_name?.match(/-(\d+)$/)?.[1] || 0);
    if (buildBaru > BUILD) {
      const banner = $('updateBanner');
      banner.hidden = false;
      banner.innerHTML = '';
      const teks = document.createElement('span');
      teks.textContent = `update build ${buildBaru} tersedia`;
      const tautan = document.createElement('a');
      tautan.textContent = 'unduh'; tautan.href = rilis.html_url; tautan.target = '_blank';
      banner.append(teks, tautan);
      if (!notif.some(n => n.judul === 'Update tersedia' && n.isi.includes(buildBaru))) {
        tambahNotif('Update tersedia', `build ${buildBaru} sudah rilis`);
      }
    }
  } catch { /* offline, abaikan */ }
}
cekUpdate(); setInterval(cekUpdate, 6 * 3600 * 1000);

// ---- Privacy dots + HUD volume (poll ringan, cuma baca status) ----
async function pollPrivasi() {
  if (document.hidden) return; // titiknya tidak kelihatan, jangan spawn reg.exe
  if (!setting.tampilPrivasi) { $('privasi').hidden = true; return; }
  try {
    const p = await invoke?.('privasi');
    $('dotKamera').hidden = !p?.kamera;
    $('dotMik').hidden = !p?.mikrofon;
    $('privasi').hidden = !(p?.kamera || p?.mikrofon);
  } catch { $('privasi').hidden = true; }
}
pollPrivasi(); setInterval(pollPrivasi, 8000);
let volumeTerakhir = null, timerHud = null;
async function pollVolume() {
  if (!setting.hudVolume) return;
  if (document.hidden) { volumeTerakhir = null; return; } // HUD tidak kelihatan
  try {
    const v = await invoke?.('volume');
    if (!v) return;
    const kunci = v.bisu ? -1 : v.persen;
    if (volumeTerakhir !== null && kunci !== volumeTerakhir) {
      $('hud').textContent = v.bisu ? 'bisu' : `volume ${v.persen}%`;
      $('hud').hidden = false;
      clearTimeout(timerHud);
      timerHud = setTimeout(() => { $('hud').hidden = true; }, 1600);
    }
    volumeTerakhir = kunci;
  } catch { /* bukan Windows */ }
}
pollVolume(); setInterval(pollVolume, 1200);

// ---- Pilihan monitor ----
invoke?.('daftar_monitor').then(daftar => {
  const wadah = $('setMonitor'); wadah.innerHTML = '';
  (daftar?.length ? daftar : ['Utama']).forEach((nama, i) => {
    const b = document.createElement('button');
    b.textContent = String(i + 1); b.title = nama;
    b.classList.toggle('aktif', setting.monitor === i);
    b.onclick = () => { setting.monitor = i; simpanSetting(); terapkanSetting();
      wadah.querySelectorAll('button').forEach((x, j) => x.classList.toggle('aktif', j === i)); };
    wadah.append(b);
  });
}).catch(() => {});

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
    if (--sisa <= 0) { sisa = 0; jalan = false; clearInterval(timer); tambahNotif('Pomodoro selesai', 'waktunya istirahat'); setBuka(true); pilihTab('fokus'); }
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
$('minumTambah').onclick = () => { const sebelum = minum.ml; minum.ml += 250; tampilMinum(); if (sebelum < minum.target && minum.ml >= minum.target) tambahNotif('Target minum tercapai', `${minum.ml} ml hari ini`); };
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
  if (kunci === 'transferHp') aturTransfer();
  if (kunci === 'mcpBridge') aturMcp();
  if (kunci === 'terjemahLirik') { indeksAktif = -2; tampilMusik(); }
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

// ---- Terjemahan lirik (MyMemory gratis tanpa key, cache per baris) ----
// Cache dibatasi biar heap webview tidak tumbuh terus selama aplikasi hidup.
function cacheBatasi(cache, kunci, nilai, maks) {
  cache.set(kunci, nilai);
  while (cache.size > maks) cache.delete(cache.keys().next().value);
}
const cacheTerjemah = new Map();
let terjemahUntuk = '';
async function terjemahkan(teks) {
  const el = $('lirikTerjemah');
  if (!setting.terjemahLirik || !teks) { el.hidden = true; return; }
  if (cacheTerjemah.has(teks)) {
    const hasil = cacheTerjemah.get(teks);
    el.textContent = hasil; el.hidden = !hasil; return;
  }
  terjemahUntuk = teks;
  try {
    const q = new URLSearchParams({ q: teks.slice(0, 450), langpair: 'en|id' });
    const r = await fetch('https://api.mymemory.translated.net/get?' + q);
    const data = r.ok ? await r.json() : null;
    let hasil = data?.responseData?.translatedText || '';
    if (hasil.toLowerCase() === teks.toLowerCase()) hasil = '';
    cacheBatasi(cacheTerjemah, teks, hasil, 200);
    if (terjemahUntuk === teks && setting.terjemahLirik) { el.textContent = hasil; el.hidden = !hasil; }
  } catch { cacheBatasi(cacheTerjemah, teks, '', 200); }
}

// ---- Transfer file HP + MCP bridge: server lokal di Rust,
// hanya jalan kalau toggle-nya nyala (default mati = nol beban) ----
async function aturTransfer() {
  const el = $('transferInfo');
  try {
    const alamat = await invoke?.('transfer_atur', { aktif: setting.transferHp });
    if (setting.transferHp && alamat) {
      el.innerHTML = '';
      el.append('dari HP buka ');
      const b = document.createElement('b'); b.textContent = alamat; el.append(b);
      el.append(' (WiFi yang sama), file masuk Downloads/ArusinIsland');
      el.hidden = false;
    } else el.hidden = true;
  } catch { el.hidden = true; }
}
async function aturMcp() {
  try { await invoke?.('mcp_atur', { aktif: setting.mcpBridge }); } catch { /* abaikan */ }
  if (setting.mcpBridge) kirimStatusMcp();
}
function kirimStatusMcp() {
  if (!setting.mcpBridge) return;
  try { invoke?.('mcp_status_atur', { status: JSON.stringify({
    musik: media ? { judul: media.judul, artis: media.artis, main: media.main, posisi: Math.round(posisiKini()), durasi: Math.round(media.durasi) } : null,
    pomodoro: { sisaDetik: sisa, jalan },
    todo: todo.map(t => ({ teks: t.teks, beres: t.beres })),
    minumMl: minum.ml,
  }) }).catch(() => {}); } catch { /* media belum siap */ }
}
setInterval(kirimStatusMcp, 5000);
aturTransfer(); aturMcp();

// ---- Sadar fullscreen: sembunyi saat aplikasi fullscreen ----
let sembunyiFullscreen = false;
async function pollFullscreen() {
  if (!setting.sadarFullscreen || !invoke) return;
  try {
    const penuh = await invoke('layar_penuh');
    if (penuh && !sembunyiFullscreen) { sembunyiFullscreen = true; await invoke('sembunyi').catch(() => {}); }
    else if (!penuh && sembunyiFullscreen) { sembunyiFullscreen = false; await invoke('tampil').catch(() => {}); }
  } catch { /* abaikan */ }
}
setInterval(pollFullscreen, 2000);

// ---- Lirik sinkron: info lagu dari SMTC lewat Rust, lirik dari LRCLIB ----
let media = null, mediaPada = 0, kunciLagu = '', lirik = null, indeksAktif = -2, coverKunci = '', coverSimpan = null;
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
    cacheBatasi(cacheLirik, kunci, hasil, 20);
    if (kunci === kunciLagu) { lirik = hasil; gambarDaftarLirik(); }
  } catch { cacheBatasi(cacheLirik, kunci, [], 20); if (kunci === kunciLagu) { lirik = []; gambarDaftarLirik(); } }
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
  if (!$('bateraiKecil').hidden) overhead += 62;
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
  if (tampilMusik.laguTerakhir !== kunciLagu) {
    tampilMusik.laguTerakhir = kunciLagu;
    $('judulLagu').textContent = media.judul;
    $('artisLagu').textContent = media.artis;
  }
  if (media.cover_kunci !== coverKunci) {
    coverKunci = media.cover_kunci || '';
    coverSimpan = media.cover || null;
    $('coverImg').hidden = !coverSimpan;
    $('coverNada').hidden = !!coverSimpan;
    if (coverSimpan) $('coverImg').src = coverSimpan;
    else $('coverImg').removeAttribute('src');
  }
  const ikonToggle = media.main
    ? '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="5" width="4" height="14" rx="1"/></svg>'
    : '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M8 5.5v13l11-6.5z"/></svg>';
  if ($('musikToggle').dataset.main !== String(!!media.main)) {
    $('musikToggle').dataset.main = String(!!media.main);
    $('musikToggle').innerHTML = ikonToggle;
  }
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
  const teksAktif = aktif || media.judul;
  if ($('lirikAktif').textContent !== teksAktif) {
    $('lirikAktif').textContent = teksAktif;
    $('lirikAktif').classList.remove('ganti'); void $('lirikAktif').offsetWidth;
    $('lirikAktif').classList.add('ganti');
    $('laguKecil').classList.remove('ganti'); void $('laguKecil').offsetWidth;
    $('laguKecil').classList.add('ganti');
  }
  if ($('lirikBerikut').textContent !== berikut) $('lirikBerikut').textContent = berikut;
  if (tampilMusik.terjemahTerakhir !== aktif) { tampilMusik.terjemahTerakhir = aktif; terjemahkan(aktif); }
  const teksNotch = setting.tampilLirik ? (aktif || media.judul) : media.judul;
  if ($('laguKecil').textContent !== teksNotch) $('laguKecil').textContent = teksNotch;
  sesuaikanLebar(teksNotch);
  $('progresIsi').style.transform = `scaleX(${media.durasi ? Math.min(1, posisiKini() / media.durasi) : 0})`;
}

async function pollMedia() {
  try {
    const m = await invoke?.('media_now', { coverKunci: coverKunci || null });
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
async function loopMedia() {
  await pollMedia();
  // Lagi main: 1 detik biar lirik sinkron. Jeda/tidak ada lagu: santai.
  // Jendela sembunyi (tray/fullscreen): 5 detik, tidak ada yang lihat.
  setTimeout(loopMedia, document.hidden ? 5000 : media?.main ? 1000 : 3000);
}
loopMedia();
setInterval(() => { if (!document.hidden && (media?.main || buka)) tampilMusik(); }, 250);

for (const [id, aksi] of [['musikToggle', 'toggle'], ['musikNext', 'next'], ['musikPrev', 'prev']]) {
  $(id).onclick = async () => { await invoke?.('media_control', { aksi }).catch(() => {}); setTimeout(pollMedia, 300); };
}
