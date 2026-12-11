import { afterEach, describe, expect, it, vi } from 'vitest';

import { createKeepAwakeVideo } from './keep-awake-video';

class TestVideo extends EventTarget {
  currentSrc = '';
  currentTime = 0;
  loop = false;
  sources: { src: string }[] = [];

  append(...sources: { src: string }[]) {
    this.sources.push(...sources);
  }

  pause() {
    this.dispatchEvent(new Event('pause'));
  }
}

const setup = () => {
  const video = new TestVideo();
  vi.stubGlobal('document', {
    createElement: (tag: string) => (tag === 'video' ? video : {}),
  });
  const onStopped = vi.fn();
  const playback = createKeepAwakeVideo(onStopped);

  return { video, onStopped, playback };
};

afterEach(() => vi.unstubAllGlobals());

describe('Keep Awake video', () => {
  it('loops the selected WebM without seeking on timeupdate', () => {
    const { video } = setup();
    video.currentSrc = video.sources[0].src;
    video.dispatchEvent(new Event('loadedmetadata'));
    video.currentTime = 1.05;
    video.dispatchEvent(new Event('timeupdate'));

    expect(video.loop).toBe(true);
    expect(video.currentTime).toBe(1.05);
  });

  it('reports playback ending and ignores an intentional stop', () => {
    const { video, onStopped, playback } = setup();
    video.dispatchEvent(new Event('ended'));
    expect(onStopped).toHaveBeenCalledOnce();

    playback.stop();
    expect(onStopped).toHaveBeenCalledOnce();
  });
});
