// crypto-js 3.x draws salts, keys and padding from Math.random and stretches one 32-bit seed over them, so they can
// be guessed. All of them go through WordArray.random; this takes its words from the operating system instead.
// Newer releases also change the default key derivation, so scripts could no longer read data they encrypted before.
const CryptoJS = require('crypto-js');
const randomWord = require('host:random-word');

const { WordArray } = CryptoJS.lib;
WordArray.random = (nBytes) => {
  const words = [];
  for (let at = 0; at < nBytes; at += 4) words.push(randomWord());
  return new WordArray.init(words, nBytes);
};

module.exports = CryptoJS;
