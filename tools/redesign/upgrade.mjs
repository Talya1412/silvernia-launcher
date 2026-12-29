// preview.4 upgrade chain — composed after redesign() in prepare-assets.
import { identityUI } from './identity-ui.mjs';
import { weekly } from './weekly.mjs';
import { tagFacets } from './tag-facets.mjs';
import { launchGuard } from './launch-guard.mjs';
import { loaderHealth } from './loader-health.mjs';
import { reviewMods } from './review.mjs';
import { cameraPanel } from './camera.mjs';
import { packImport } from './pack-import.mjs';
import { voicePanel } from './voice.mjs';
import { releases } from './releases.mjs';
import { assistantPanel } from './assistant.mjs';
import { taskControls } from './task-controls.mjs';
import { childSessionPanel } from './child-session.mjs';
import { modulusAccess } from './modulus.mjs';
import { downloadCenter } from './download-center.mjs';
import { packDrop } from './pack-drop.mjs';
import { ownershipPanel } from './ownership.mjs';
import { performancePass } from './performance.mjs';
import { nativeModulus } from './native-modulus.mjs';
import { separationPanel } from './separation.mjs';
import { restoreModPanel } from './restore-mod.mjs';
import { toolsLayout } from './tools-layout.mjs';

export function previewFive(source) {
  return [nativeModulus, separationPanel, restoreModPanel, toolsLayout].reduce((s, fn) => fn(s), source);
}

export const previewFiveStyles = ['native-modulus', 'separation', 'restore-mod', 'tools-layout'];

export function upgrade(source) {
  return [identityUI, weekly, tagFacets, launchGuard, loaderHealth, reviewMods, cameraPanel, packImport, voicePanel, releases, assistantPanel, taskControls, childSessionPanel, modulusAccess, downloadCenter, packDrop, ownershipPanel, performancePass].reduce((s, fn) => fn(s), source);
}

export const upgradeStyles = ['weekly', 'tag-facets', 'review', 'camera', 'pack-import', 'voice', 'releases', 'assistant', 'task-controls', 'child-session', 'modulus', 'download-center', 'pack-drop', 'performance'];
