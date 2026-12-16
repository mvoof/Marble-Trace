const dialog = document.querySelector('.cockpit');
const frame = dialog.querySelector('.cockpit-frame');
const widget = frame.querySelector('.cockpit-widget');
const image = widget.querySelector('img');
const scale = dialog.querySelector('input');
const readout = dialog.querySelector('output');
const launch = document.querySelector('[data-try-widget]');
const captureScale = 3;
const screenWidth = 2560;
let horizontal = 0.9;
let vertical = 0.12;
let drag;
let naturalWidth;
let naturalHeight;

const clamp = (value) => Math.min(1, Math.max(0, value));

const position = () => {
  const width = frame.clientWidth;
  const height = frame.clientHeight;
  const pixelRatio = width / screenWidth;
  const ratio = Math.min(
    (pixelRatio * scale.valueAsNumber) / 100,
    width / naturalWidth,
    height / naturalHeight
  );
  const drawnWidth = naturalWidth * ratio;
  const drawnHeight = naturalHeight * ratio;

  widget.style.width = drawnWidth + 'px';
  widget.style.height = drawnHeight + 'px';
  widget.style.left = (width - drawnWidth) * horizontal + 'px';
  widget.style.top = (height - drawnHeight) * vertical + 'px';
  readout.value = Math.round((ratio / pixelRatio) * 100) + '%';
};

const resize = () => {
  if (!dialog.open) {
    return;
  }

  const fit = Math.floor(
    100 *
      Math.min(
        screenWidth / naturalWidth,
        (screenWidth * frame.clientHeight) / frame.clientWidth / naturalHeight
      )
  );
  scale.max = String(Math.min(175, fit));
  scale.min = String(Math.min(50, Math.floor(fit / 2)));
  scale.value = String(Math.min(scale.valueAsNumber, fit));
  position();
};

launch.hidden = false;
launch.addEventListener('click', () => {
  const selected = document.querySelector(
    '.wg-setups:not([hidden]) .wg-setup.is-active img'
  );
  naturalWidth = Number(selected.getAttribute('width')) / captureScale;
  naturalHeight = Number(selected.getAttribute('height')) / captureScale;
  dialog.querySelector('h3').textContent =
    document.querySelector('.wg-name').textContent;
  image.src = selected.src;
  horizontal = 0.9;
  vertical = 0.12;
  scale.max = '175';
  scale.min = '50';
  scale.value = '100';
  dialog.showModal();
  resize();
  widget.focus();
});

widget.addEventListener('pointerdown', (event) => {
  const rect = widget.getBoundingClientRect();
  widget.setPointerCapture(event.pointerId);
  drag = { left: event.clientX - rect.left, top: event.clientY - rect.top };
});

widget.addEventListener('pointermove', (event) => {
  if (!drag || !widget.hasPointerCapture(event.pointerId)) {
    return;
  }

  const bounds = frame.getBoundingClientRect();
  horizontal = clamp(
    (event.clientX - bounds.left - drag.left) /
      Math.max(1, bounds.width - widget.offsetWidth)
  );
  vertical = clamp(
    (event.clientY - bounds.top - drag.top) /
      Math.max(1, bounds.height - widget.offsetHeight)
  );
  position();
});

widget.addEventListener('lostpointercapture', () => {
  drag = null;
});

const directions = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};
widget.addEventListener('keydown', (event) => {
  const direction = directions[event.key];

  if (direction) {
    event.preventDefault();
    horizontal = clamp(horizontal + direction[0] / 20);
    vertical = clamp(vertical + direction[1] / 20);
    position();
  }
});

scale.addEventListener('input', position);
new ResizeObserver(resize).observe(frame);
dialog
  .querySelector('[data-exit-cockpit]')
  .addEventListener('click', () => dialog.close());
dialog.addEventListener('close', () => image.removeAttribute('src'));
