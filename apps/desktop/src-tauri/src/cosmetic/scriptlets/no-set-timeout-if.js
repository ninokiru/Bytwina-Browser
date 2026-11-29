function bytwina_no_settimeout_if(needle) {
  try {
    if (typeof window.setTimeout !== 'function' || window.setTimeout.__bytwina) { return; }
    var text = needle === undefined || needle === null ? '' : String(needle);
    if (text === '') { return; }
    var original = window.setTimeout;
    var wrapped = function (handler) {
      var source = typeof handler === 'string' ? handler : (handler && handler.toString ? handler.toString() : '');
      if (source.indexOf(text) !== -1) { return 0; }
      return original.apply(window, arguments);
    };
    wrapped.__bytwina = true;
    window.setTimeout = wrapped;
  } catch (e) {}
}
