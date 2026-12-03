// Mostra o número da última versão. Se a consulta falhar, o texto fixo permanece.
fetch("https://api.github.com/repos/semzebra/recorte/releases/latest")
  .then(function (r) { return r.ok ? r.json() : null; })
  .then(function (j) {
    if (!j || !j.tag_name) return;
    document.querySelectorAll("[data-versao]").forEach(function (el) {
      el.textContent = j.tag_name;
    });
  })
  .catch(function () {});
