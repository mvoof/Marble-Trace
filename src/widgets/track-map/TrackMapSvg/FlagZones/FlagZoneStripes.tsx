import { useId } from 'react';
import { observer } from 'mobx-react-lite';

import {
  FLAG_ZONE_BLINK,
  splitFlagZoneAtStartFinish,
  type FlagZone,
} from '@entities/incidents/flag-zones';
import { useBlink } from '@shared/hooks/useBlink';

import styles from './FlagZoneStripes.module.scss';
import type { FlagZoneStyle } from '@shared/contracts/widget-choices';
import { cx } from '@shared/lib/class-names';

interface FlagZoneStripesProps {
  zones: FlagZone[];
  svgPath: string;
  trackViewBox: string;
  pathLength: number;
  strokeWidth: number;
  blink: boolean;
  zoneStyle: FlagZoneStyle;
}

/** Hazard bars, in the yellow the flag widgets already use for a local yellow. */
const BAR_COLOR = '#eab308';
const GAP_COLOR = '#eab308';
const GAP_OPACITY = 0.34;

/** Side of one hazard tile before the 45° rotation, in path units. */
const TILE_SIZE_RATIO = 1.05;
/** How far past the surface the glow spills on each side. */
const GLOW_WIDTH_RATIO = 1.55;
/** Width of one outline rail, as a share of the track surface. */
const OUTLINE_RAIL_RATIO = 0.22;
/** The default SVG miter join can extend this far from the path. */
const MASK_PADDING_RATIO = 2;

/**
 * The flag zones drawn onto the track surface: one more `<use>` of the same
 * path, with a hazard `<pattern>` where the sector arcs put a colour. The
 * stripes follow the track's curvature for free, and a car dot — drawn after
 * this layer — is never covered by them.
 */
export const FlagZoneStripes = observer(
  ({
    zones,
    svgPath,
    trackViewBox,
    pathLength,
    strokeWidth,
    blink,
    zoneStyle,
  }: FlagZoneStripesProps) => {
    const uniqueId = useId();
    const patternId = `${uniqueId}-pattern`;
    const maskId = `${uniqueId}-mask`;
    const hazardBlinkRef = useBlink<SVGGElement>(
      blink && zones.some((zone) => zone.isActive) ? FLAG_ZONE_BLINK : null
    );

    if (zones.length === 0 || pathLength === 0) {
      return null;
    }

    const tileSize = strokeWidth * TILE_SIZE_RATIO;
    const segments = zones.flatMap((zone, zoneIndex) =>
      splitFlagZoneAtStartFinish(zone).map((segment, segmentIndex) => ({
        key: `${zoneIndex}-${segmentIndex}`,
        isActive: zone.isActive,
        startDist: segment.startPct * pathLength,
        length: (segment.endPct - segment.startPct) * pathLength,
      }))
    );

    // A zone whose car has recovered is still information — marbles and a slow
    // rejoin outlive the spin — but it stops flashing and steps back. That is
    // per zone: one car still stranded must not drag every cleared marker back
    // up to full strength with it, so the two states are two layers.
    const activeSegments = segments.filter((segment) => segment.isActive);
    const clearedSegments = segments.filter((segment) => !segment.isActive);

    // Outline style keeps the same pattern, colour and opacity and only takes
    // the middle out: a mask paints the full surface width, then knocks the
    // inner part back out, leaving a rail along each edge of the track. Masking
    // rather than covering matters — the sector arc runs underneath, and
    // painting the centre back over would erase its colour.
    const isOutline = zoneStyle === 'outline';
    const innerWidth = strokeWidth * (1 - 2 * OUTLINE_RAIL_RATIO);
    // Follow mode moves the viewport. Bound the mask in track coordinates so
    // it still covers the same path when the viewport pans, zooms or rotates.
    const [trackX, trackY, trackWidth, trackHeight] = trackViewBox
      .split(' ')
      .map(Number);
    const maskPadding = strokeWidth * MASK_PADDING_RATIO;

    const renderLayer = (
      layerSegments: typeof segments,
      layerIsActive: boolean
    ) => {
      if (layerSegments.length === 0) {
        return null;
      }

      const layerClass = cx(
        styles.zoneLayer,
        layerIsActive ? '' : styles.zoneLayerCleared,
        blink && layerIsActive ? styles.zoneLayerBlink : ''
      );

      return (
        <g
          ref={layerIsActive ? hazardBlinkRef : undefined}
          className={layerClass}
        >
          {/* The glow is an inner wash, so the outline style does without it. */}
          {!isOutline &&
            layerSegments.map((segment) => (
              <path
                key={`glow-${segment.key}`}
                d={svgPath}
                fill="none"
                stroke={BAR_COLOR}
                strokeWidth={strokeWidth * GLOW_WIDTH_RATIO}
                strokeLinecap="butt"
                strokeDasharray={`0 ${segment.startDist} ${segment.length} ${pathLength}`}
                className={styles.zoneGlow}
              />
            ))}

          <g mask={isOutline ? `url(#${maskId})` : undefined}>
            {layerSegments.map((segment) => (
              <path
                key={`surface-${segment.key}`}
                d={svgPath}
                fill="none"
                stroke={`url(#${patternId})`}
                strokeWidth={strokeWidth}
                strokeLinecap="butt"
                strokeDasharray={`0 ${segment.startDist} ${segment.length} ${pathLength}`}
                className={styles.zoneSurface}
              />
            ))}
          </g>
        </g>
      );
    };

    return (
      <g pointerEvents="none">
        <defs>
          <pattern
            id={patternId}
            width={tileSize}
            height={tileSize}
            patternUnits="userSpaceOnUse"
            patternTransform="rotate(45)"
          >
            <rect
              width={tileSize}
              height={tileSize}
              fill={GAP_COLOR}
              opacity={GAP_OPACITY}
            />
            <rect width={tileSize / 2} height={tileSize} fill={BAR_COLOR} />
            <animateTransform
              attributeName="patternTransform"
              type="translate"
              from="0 0"
              to={`${tileSize} 0`}
              dur="1.6s"
              repeatCount="indefinite"
              additive="sum"
            />
          </pattern>

          {isOutline && (
            <mask
              id={maskId}
              maskUnits="userSpaceOnUse"
              x={trackX - maskPadding}
              y={trackY - maskPadding}
              width={trackWidth + 2 * maskPadding}
              height={trackHeight + 2 * maskPadding}
            >
              {segments.map((segment) => (
                <path
                  key={`show-${segment.key}`}
                  d={svgPath}
                  fill="none"
                  stroke="#ffffff"
                  strokeWidth={strokeWidth}
                  strokeLinecap="butt"
                  strokeDasharray={`0 ${segment.startDist} ${segment.length} ${pathLength}`}
                />
              ))}

              {segments.map((segment) => (
                <path
                  key={`hide-${segment.key}`}
                  d={svgPath}
                  fill="none"
                  stroke="#000000"
                  strokeWidth={innerWidth}
                  strokeLinecap="butt"
                  strokeDasharray={`0 ${segment.startDist} ${segment.length} ${pathLength}`}
                />
              ))}
            </mask>
          )}
        </defs>

        {renderLayer(clearedSegments, false)}
        {renderLayer(activeSegments, true)}
      </g>
    );
  }
);
