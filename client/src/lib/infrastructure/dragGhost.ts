/**
 * Creates a compact floating drag ghost chip (~140-200px) so dragging sidebar rows
 * or object cards doesn't produce an oversized browser snapshot ghost.
 */
export function setCompactDragImage(
  e: DragEvent,
  label: string,
  color: string = '#FF7A00'
) {
  if (!e.dataTransfer || typeof document === 'undefined') return;

  const chip = document.createElement('div');
  chip.style.position = 'fixed';
  chip.style.top = '-9999px';
  chip.style.left = '-9999px';
  chip.style.zIndex = '9999';
  chip.style.display = 'inline-flex';
  chip.style.alignItems = 'center';
  chip.style.gap = '6px';
  chip.style.maxWidth = '180px';
  chip.style.padding = '6px 10px';
  chip.style.borderRadius = '10px';
  chip.style.background = '#141414';
  chip.style.border = `1px solid ${color}66`;
  chip.style.color = '#F5F5F5';
  chip.style.fontSize = '12px';
  chip.style.fontWeight = '500';
  chip.style.boxShadow = '0 8px 20px rgba(0, 0, 0, 0.6)';
  chip.style.pointerEvents = 'none';

  const dot = document.createElement('span');
  dot.style.width = '8px';
  dot.style.height = '8px';
  dot.style.borderRadius = '9999px';
  dot.style.background = color;
  dot.style.flexShrink = '0';

  const text = document.createElement('span');
  text.textContent = label.trim() || 'Item';
  text.style.overflow = 'hidden';
  text.style.textOverflow = 'ellipsis';
  text.style.whiteSpace = 'nowrap';

  chip.appendChild(dot);
  chip.appendChild(text);
  document.body.appendChild(chip);

  e.dataTransfer.setDragImage(chip, 16, 16);

  requestAnimationFrame(() => {
    chip.remove();
  });
}
