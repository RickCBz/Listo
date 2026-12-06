// Repositorio en GitHub, "usuario/repositorio". Es el único lugar donde se configura.
const REPO = "RickCBz/Listo";

const $$ = (sel) => document.querySelectorAll(sel);

$$("[data-download]").forEach((a) => (a.href = `https://github.com/${REPO}/releases/latest`));
$$("[data-repo]").forEach((a) => (a.href = `https://github.com/${REPO}`));

async function latestRelease() {
  if (REPO === "OWNER/REPO") return;
  try {
    const res = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`);
    if (!res.ok) return;
    const release = await res.json();
    const exe = release.assets.find((a) => a.name.endsWith("-setup.exe"));
    if (!exe) return;
    // Listo_0.1.0_x64-setup.exe -> 0.1.0
    const version = exe.name.split("_")[1] ?? release.tag_name.replace(/^\D+/, "");
    const mb = (exe.size / 1048576).toLocaleString(undefined, { maximumFractionDigits: 1 });
    $$("[data-download]").forEach((a) => (a.href = exe.browser_download_url));
    $$("[data-filename]").forEach((el) => (el.textContent = exe.name));
    $$("[data-release]").forEach((el) => {
      el.textContent = `v${version} · ${mb} MB`;
      el.hidden = false;
    });
  } catch {
    // Sin conexión o sin cupo en la API: queda el enlace a la última versión.
  }
}
latestRelease();

// Reloj del turno de pick: 30 s comprimidos; bloquea cuando quedan 5.
const clock = document.querySelector("[data-clock]");
if (clock && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
  const sec = clock.querySelector("[data-sec]");
  const replay = clock.querySelector("[data-replay]");
  let frame;

  const show = (left) => {
    sec.textContent = Math.ceil(left);
    clock.style.setProperty("--p", (30 - left) / 30);
    clock.classList.toggle("locked", left <= 5);
  };

  const play = () => {
    cancelAnimationFrame(frame);
    const start = performance.now();
    const tick = (now) => {
      const left = Math.max(30 - ((now - start) / 3600) * 25, 5);
      show(left);
      if (left > 5) frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
  };

  show(30);
  replay.hidden = false;
  replay.addEventListener("click", play);
  new IntersectionObserver((entries, io) => {
    if (entries[0].isIntersecting) {
      io.disconnect();
      play();
    }
  }, { threshold: 0.6 }).observe(clock);
}
