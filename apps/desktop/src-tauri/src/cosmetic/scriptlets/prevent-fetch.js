function bytwina_prevent_fetch(pattern) {
  try {
    if (typeof window.fetch !== 'function' || window.fetch.__bytwina) { return; }
    var needle = pattern === undefined || pattern === null ? '' : String(pattern);
    if (needle === '') { return; }
    var original = window.fetch;
    var wrapped = function (input) {
      var url = typeof input === 'string' ? input : (input && input.url) || '';
      if (String(url).indexOf(needle) !== -1) {
        return Promise.resolve(new Response('', { status: 200, statusText: 'OK' }));
      }
      return original.apply(window, arguments);
    };
    wrapped.__bytwina = true;
    window.fetch = wrapped;
  } catch (e) {}
}
