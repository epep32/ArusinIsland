const $ = id => document.getElementById(id);
const invoke = window.__TAURI__?.core?.invoke;
const KECIL = [190, 44], BESAR = [430, 252];
let buka = false, anim = null;

// Animasi ukuran jendela dari Rust supaya tengah-atas tetap jadi jangkar,
// area transparan tidak menghalangi klik aplikasi di bawahnya.
function ubahUkuran([w, h]) {
  if (!invoke) return;
  cancelAnimationFrame(anim);
  const dari = [innerWidth, innerHeight], mulai = performance.now();
  const langkah = t => {
    const p = Math.min(1, (t - mulai) / 320), e = 1 - Math.pow(1 - p, 3);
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
  $('tanggal').textContent = d.toLocaleDateString('id-ID', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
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
    if (--sisa <= 0) { sisa = 0; jalan = false; clearInterval(timer); setBuka(true); }
    tampilPomo();
  }, 1000);
  tampilPomo();
};
$('pomoReset').onclick = () => { jalan = false; clearInterval(timer); sisa = DURASI; tampilPomo(); };
tampilPomo();
