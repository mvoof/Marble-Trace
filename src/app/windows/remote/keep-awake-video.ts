import webmUrl from './keep-awake.webm?url';
import mp4Url from './keep-awake.mp4?url';

const MP4_SEEK_AFTER_SECONDS = 0.5;

export const createKeepAwakeVideo = (onStopped: () => void) => {
  const listeners = new AbortController();
  const options = { signal: listeners.signal };
  const video = document.createElement('video');
  video.playsInline = true;

  const webm = document.createElement('source');
  webm.src = webmUrl;
  webm.type = 'video/webm';

  const mp4 = document.createElement('source');
  mp4.src = mp4Url;
  mp4.type = 'video/mp4';

  const seekMp4 = () => {
    if (video.currentTime > MP4_SEEK_AFTER_SECONDS) {
      video.currentTime = Math.random();
    }
  };

  const configurePlayback = () => {
    if (video.currentSrc === webm.src) {
      video.loop = true;
    } else {
      video.addEventListener('timeupdate', seekMp4, options);
    }
  };

  video.addEventListener('loadedmetadata', configurePlayback, {
    ...options,
    once: true,
  });
  video.addEventListener('pause', onStopped, options);
  video.addEventListener('ended', onStopped, options);
  video.addEventListener('error', onStopped, options);
  video.append(webm, mp4);

  const play = () => video.play();
  const stop = () => {
    listeners.abort();
    video.pause();
  };

  return { play, stop };
};
