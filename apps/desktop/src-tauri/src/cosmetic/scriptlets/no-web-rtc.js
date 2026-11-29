function bytwina_no_webrtc() {
  var names = ['RTCPeerConnection', 'webkitRTCPeerConnection'];
  var blocked = function () { throw new Error('bytwina-nowebrtc'); };
  for (var i = 0; i < names.length; i += 1) {
    try {
      Object.defineProperty(window, names[i], {
        get: function () { return blocked; },
        set: function () {},
        configurable: true
      });
    } catch (e) {}
  }
}
