#!/usr/bin/env node
/** 背景音乐播放顺序的自检：node script/music-check.mjs */
import assert from 'node:assert/strict';
import { nextTrackIndex } from '../apps/viewer/src/lib/music.ts';

const zero = () => 0;
const nearOne = () => 0.999999;

// 没有音乐
assert.equal(nextTrackIndex(0, 'random', -1, -1, true), -1);

// 顺序播放（含列表循环）
assert.equal(nextTrackIndex(3, 'sequential', -1, -1, true), 0);
assert.equal(nextTrackIndex(3, 'sequential', -1, 0, false), 1);
assert.equal(nextTrackIndex(3, 'sequential', -1, 2, false), 0);
assert.equal(nextTrackIndex(1, 'sequential', -1, 0, false), 0);

// 随机播放：第一次全覆盖，之后一定换一首
assert.equal(nextTrackIndex(3, 'random', -1, -1, true, () => 0), 0);
assert.equal(nextTrackIndex(3, 'random', -1, -1, true, nearOne), 2);
assert.equal(nextTrackIndex(3, 'random', -1, 0, false, zero), 1);
assert.equal(nextTrackIndex(3, 'random', -1, 1, false, zero), 2);
assert.equal(nextTrackIndex(3, 'random', -1, 2, false, zero), 0);
assert.equal(nextTrackIndex(3, 'random', -1, 2, false, nearOne), 1);
assert.equal(nextTrackIndex(1, 'random', -1, 0, false), 0);

// 固定播放一首；引用失效时退回第一首
assert.equal(nextTrackIndex(3, 'fixed', 2, 0, false), 2);
assert.equal(nextTrackIndex(3, 'fixed', 2, 2, false), 2);
assert.equal(nextTrackIndex(3, 'fixed', -1, 2, false), 0);

console.log('music order ok');
