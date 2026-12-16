const visibilityKey = document.querySelector('.visibility-key');

if (visibilityKey) {
  visibilityKey.hidden = false;
  visibilityKey.addEventListener('click', () => {
    visibilityKey.setAttribute(
      'aria-pressed',
      String(visibilityKey.getAttribute('aria-pressed') !== 'true')
    );
  });
}

// Highlight the actual controls in the full 1600 x 970 capture.
const guide = document.querySelector('.analysis-guide');

if (guide) {
  const regions = [
    [14, 199, 300, 184],
    [14, 392, 300, 258],
    [329, 210, 115, 30],
    [888, 245, 85, 716],
    [111, 155, 65, 40],
  ];
  const entries = Array.from(guide.querySelectorAll('details'));
  const highlight = document.querySelector('.analysis-focus');
  const updateRegion = () => {
    const region = regions[entries.findIndex((entry) => entry.open)];
    highlight.hidden = !region;

    if (region) {
      const [left, top, width, height] = region;
      highlight.style.left = left / 16 + '%';
      highlight.style.top = top / 9.7 + '%';
      highlight.style.width = width / 16 + '%';
      highlight.style.height = height / 9.7 + '%';
    }
  };

  guide.addEventListener('toggle', updateRegion, true);
  updateRegion();
}
