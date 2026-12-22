// Padrs landing site — small progressive enhancements, no dependencies.
(function () {
  "use strict";

  var year = document.getElementById("year");
  if (year) {
    year.textContent = String(new Date().getFullYear());
  }

  /* ---------- Header / mobile nav ---------- */

  var header = document.getElementById("site-header");
  var navToggle = document.querySelector(".nav-toggle");
  var nav = document.getElementById("primary-nav");

  if (header) {
    var updateHeader = function () {
      header.classList.toggle("is-scrolled", window.scrollY > 6);
    };
    updateHeader();
    window.addEventListener("scroll", updateHeader, { passive: true });
  }

  if (navToggle && nav) {
    var setNavOpen = function (open) {
      navToggle.setAttribute("aria-expanded", open ? "true" : "false");
      navToggle.setAttribute("aria-label", open ? "Close navigation menu" : "Open navigation menu");
      nav.classList.toggle("is-open", open);
    };

    navToggle.addEventListener("click", function () {
      setNavOpen(navToggle.getAttribute("aria-expanded") !== "true");
    });

    nav.querySelectorAll("a").forEach(function (link) {
      link.addEventListener("click", function () {
        setNavOpen(false);
      });
    });

    document.addEventListener("keydown", function (event) {
      if (event.key === "Escape" && navToggle.getAttribute("aria-expanded") === "true") {
        setNavOpen(false);
        navToggle.focus();
      }
    });

    document.addEventListener("click", function (event) {
      if (
        navToggle.getAttribute("aria-expanded") === "true" &&
        !nav.contains(event.target) &&
        !navToggle.contains(event.target)
      ) {
        setNavOpen(false);
      }
    });
  }

  /* ---------- Toast ---------- */

  var toast = document.getElementById("toast");
  var toastTimer = null;
  function showToast(message) {
    if (!toast) {
      return;
    }
    toast.textContent = message;
    toast.classList.add("is-visible");
    window.clearTimeout(toastTimer);
    toastTimer = window.setTimeout(function () {
      toast.classList.remove("is-visible");
    }, 2200);
  }

  /* ---------- Browser toy ---------- */

  var editor = document.getElementById("demo-editor");
  var demoApp = document.getElementById("demo-app");
  var demoPage = document.getElementById("demo-page");
  var demoRuler = document.getElementById("demo-ruler");
  var demoWords = document.getElementById("demo-words");
  var demoStatus = document.getElementById("demo-status");
  var demoTitle = document.getElementById("demo-title");

  if (!editor || !demoApp || !demoPage) {
    return;
  }

  var initialDoc = editor.innerHTML;

  function updateWords(markModified) {
    var text = (editor.innerText || "").replace(/\u00a0/g, " ");
    var words = text.trim() ? text.trim().split(/\s+/).filter(Boolean).length : 0;
    if (demoWords) {
      demoWords.textContent = "Words: " + words;
    }
    if (markModified) {
      if (demoStatus) {
        demoStatus.textContent = "Modified";
      }
      if (demoTitle) {
        demoTitle.textContent = "*Untitled - Padrs";
      }
    }
  }

  function focusEditor() {
    editor.focus();
  }

  editor.addEventListener("input", function () {
    updateWords(true);
  });

  editor.addEventListener("keyup", syncFormatState);
  editor.addEventListener("mouseup", syncFormatState);

  /* Ribbon tabs */
  var tabs = Array.prototype.slice.call(document.querySelectorAll(".demo-tab"));
  var panels = {
    file: document.getElementById("panel-file"),
    home: document.getElementById("panel-home"),
    view: document.getElementById("panel-view")
  };

  function selectTab(name, focusTab) {
    tabs.forEach(function (tab) {
      var selected = tab.id === "tab-" + name;
      tab.setAttribute("aria-selected", selected ? "true" : "false");
      tab.setAttribute("tabindex", selected ? "0" : "-1");
      if (selected && focusTab) {
        tab.focus();
      }
    });
    Object.keys(panels).forEach(function (key) {
      var panel = panels[key];
      if (!panel) {
        return;
      }
      panel.classList.toggle("is-hidden", key !== name);
    });
  }

  tabs.forEach(function (tab) {
    tab.addEventListener("click", function () {
      selectTab(tab.id.replace("tab-", ""), false);
    });
    tab.addEventListener("keydown", function (event) {
      var index = tabs.indexOf(tab);
      if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
        event.preventDefault();
        var next = (index + (event.key === "ArrowRight" ? 1 : -1) + tabs.length) % tabs.length;
        selectTab(tabs[next].id.replace("tab-", ""), true);
      } else if (event.key === "Home") {
        event.preventDefault();
        selectTab("file", true);
      } else if (event.key === "End") {
        event.preventDefault();
        selectTab("view", true);
      }
    });
  });

  /* Formatting buttons */
  var formatButtons = Array.prototype.slice.call(document.querySelectorAll("[data-cmd]"));
  formatButtons.forEach(function (button) {
    button.addEventListener("mousedown", function (event) {
      event.preventDefault();
    });
    button.addEventListener("click", function () {
      focusEditor();
      try {
        document.execCommand(button.getAttribute("data-cmd"), false, null);
      } catch (err) {
        /* Older browser without execCommand; the demo still types fine. */
      }
      syncFormatState();
      updateWords(true);
    });
  });

  function syncFormatState() {
    formatButtons.forEach(function (button) {
      var cmd = button.getAttribute("data-cmd");
      var active = false;
      try {
        active = document.queryCommandState(cmd);
      } catch (err) {
        active = false;
      }
      button.setAttribute("aria-pressed", active ? "true" : "false");
    });
  }

  var swatches = Array.prototype.slice.call(document.querySelectorAll(".swatch"));
  swatches.forEach(function (swatch) {
    swatch.addEventListener("mousedown", function (event) {
      event.preventDefault();
    });
    swatch.addEventListener("click", function () {
      focusEditor();
      try {
        document.execCommand("foreColor", false, swatch.getAttribute("data-color"));
      } catch (err) {
        /* Non-fatal in the browser toy. */
      }
      updateWords(true);
    });
  });

  var fontSelect = document.getElementById("demo-font");
  if (fontSelect) {
    fontSelect.addEventListener("change", function () {
      focusEditor();
      try {
        document.execCommand("fontName", false, fontSelect.value);
      } catch (err) {
        /* Non-fatal. */
      }
      updateWords(true);
    });
  }

  var sizeSelect = document.getElementById("demo-size");
  if (sizeSelect) {
    sizeSelect.addEventListener("change", function () {
      focusEditor();
      try {
        document.execCommand("fontSize", false, sizeSelect.value);
      } catch (err) {
        /* Non-fatal. */
      }
      updateWords(true);
    });
  }

  /* Keep selects showing the caret's formatting when possible. */
  document.addEventListener("selectionchange", function () {
    if (document.activeElement === editor) {
      syncFormatState();
    }
  });

  /* Insert picture / date */
  var pictureButton = document.getElementById("demo-insert-picture");
  if (pictureButton) {
    pictureButton.addEventListener("mousedown", function (event) {
      event.preventDefault();
    });
    pictureButton.addEventListener("click", function () {
      focusEditor();
      try {
        document.execCommand(
          "insertHTML",
          false,
          '<img src="assets/padrs-logo.png" alt="Padrs logo" width="72" height="72" style="width:72px;height:72px;border-radius:12px;">'
        );
      } catch (err) {
        /* Non-fatal. */
      }
      updateWords(true);
    });
  }

  var dateButton = document.getElementById("demo-insert-date");
  if (dateButton) {
    dateButton.addEventListener("mousedown", function (event) {
      event.preventDefault();
    });
    dateButton.addEventListener("click", function () {
      focusEditor();
      try {
        document.execCommand("insertText", false, new Date().toLocaleString());
      } catch (err) {
        /* Non-fatal. */
      }
      updateWords(true);
    });
  }

  /* Ruler visibility / word wrap / zoom */
  var rulerToggle = document.getElementById("demo-ruler-toggle");
  if (rulerToggle && demoRuler) {
    rulerToggle.addEventListener("change", function () {
      demoRuler.classList.toggle("is-hidden", !rulerToggle.checked);
    });
  }

  var wrapToggle = document.getElementById("demo-wrap-toggle");
  if (wrapToggle) {
    wrapToggle.addEventListener("change", function () {
      demoPage.classList.toggle("no-wrap", !wrapToggle.checked);
    });
  }

  var zoomSlider = document.getElementById("demo-zoom");
  var zoomOut = document.getElementById("demo-zoom-out");
  var zoomIn = document.getElementById("demo-zoom-in");
  var zoomLabel = document.getElementById("demo-zoom-label");
  var zoomStatus = document.getElementById("demo-zoom-status");

  function setZoom(value) {
    var zoom = Math.max(50, Math.min(200, Number(value) || 100));
    if (zoomSlider) {
      zoomSlider.value = String(zoom);
    }
    demoApp.style.setProperty("--demo-zoom", String(zoom / 100));
    if (zoomLabel) {
      zoomLabel.textContent = zoom + "%";
    }
    if (zoomStatus) {
      zoomStatus.textContent = zoom + "%";
    }
  }

  if (zoomSlider) {
    zoomSlider.addEventListener("input", function () {
      setZoom(zoomSlider.value);
    });
  }
  if (zoomOut) {
    zoomOut.addEventListener("click", function () {
      setZoom(Number(zoomSlider ? zoomSlider.value : 100) - 10);
    });
  }
  if (zoomIn) {
    zoomIn.addEventListener("click", function () {
      setZoom(Number(zoomSlider ? zoomSlider.value : 100) + 10);
    });
  }

  /* Ruler markers: drag or use arrow keys */
  var track = document.getElementById("demo-ruler-track");
  var markerLeft = document.getElementById("marker-left");
  var markerRight = document.getElementById("marker-right");
  var leftMargin = 12;
  var rightMargin = 12;

  function renderMargins() {
    demoApp.style.setProperty("--left-margin", String(leftMargin));
    demoApp.style.setProperty("--right-margin", String(rightMargin));
    if (markerLeft) {
      markerLeft.style.left = leftMargin + "%";
      markerLeft.setAttribute("aria-valuenow", String(Math.round(leftMargin)));
    }
    if (markerRight) {
      markerRight.style.left = 100 - rightMargin + "%";
      markerRight.setAttribute("aria-valuenow", String(Math.round(rightMargin)));
    }
  }

  function bindMarker(marker, side) {
    if (!marker || !track) {
      return;
    }
    var dragging = false;

    function setFromClientX(clientX) {
      var rect = track.getBoundingClientRect();
      if (rect.width <= 0) {
        return;
      }
      var percent = ((clientX - rect.left) / rect.width) * 100;
      var margin = side === "left" ? percent : 100 - percent;
      margin = Math.max(4, Math.min(28, margin));
      if (side === "left") {
        leftMargin = margin;
      } else {
        rightMargin = margin;
      }
      renderMargins();
    }

    marker.addEventListener("pointerdown", function (event) {
      dragging = true;
      marker.classList.add("is-dragging");
      try {
        marker.setPointerCapture(event.pointerId);
      } catch (err) {
        /* Non-fatal. */
      }
      setFromClientX(event.clientX);
      event.preventDefault();
    });

    marker.addEventListener("pointermove", function (event) {
      if (dragging) {
        setFromClientX(event.clientX);
      }
    });

    function stopDrag(event) {
      if (!dragging) {
        return;
      }
      dragging = false;
      marker.classList.remove("is-dragging");
      try {
        marker.releasePointerCapture(event.pointerId);
      } catch (err) {
        /* Non-fatal. */
      }
      if (demoStatus) {
        demoStatus.textContent = "Margins changed";
      }
    }

    marker.addEventListener("pointerup", stopDrag);
    marker.addEventListener("pointercancel", stopDrag);

    marker.addEventListener("keydown", function (event) {
      var step = event.shiftKey ? 2 : 0.5;
      var delta = 0;
      if (event.key === "ArrowRight") {
        delta = step;
      } else if (event.key === "ArrowLeft") {
        delta = -step;
      } else {
        return;
      }
      event.preventDefault();
      if (side === "left") {
        leftMargin = Math.max(4, Math.min(28, leftMargin + delta));
      } else {
        rightMargin = Math.max(4, Math.min(28, rightMargin - delta));
      }
      renderMargins();
      if (demoStatus) {
        demoStatus.textContent = "Margins changed";
      }
    });
  }

  /* Generate ruler numbers 0..8 */
  if (track) {
    for (var i = 0; i <= 8; i += 1) {
      var num = document.createElement("span");
      num.className = "ruler-num";
      num.style.left = (i / 8) * 100 + "%";
      num.textContent = String(i);
      num.setAttribute("aria-hidden", "true");
      track.appendChild(num);
    }
  }

  bindMarker(markerLeft, "left");
  bindMarker(markerRight, "right");
  renderMargins();

  /* Print preview dialog */
  var printDialog = document.getElementById("print-dialog");
  var printContent = document.getElementById("print-content");
  var printClose = document.getElementById("print-close");
  var printNow = document.getElementById("print-now");

  function openPrintPreview() {
    if (!printDialog || !printContent) {
      return;
    }
    printContent.innerHTML = editor.innerHTML;
    if (typeof printDialog.showModal === "function") {
      printDialog.showModal();
    } else {
      printDialog.setAttribute("open", "");
    }
  }

  function closePrintPreview() {
    if (!printDialog) {
      return;
    }
    if (typeof printDialog.close === "function") {
      printDialog.close();
    } else {
      printDialog.removeAttribute("open");
    }
  }

  ["demo-preview-btn", "demo-file-preview"].forEach(function (id) {
    var button = document.getElementById(id);
    if (button) {
      button.addEventListener("click", openPrintPreview);
    }
  });

  if (printClose) {
    printClose.addEventListener("click", closePrintPreview);
  }
  if (printNow) {
    printNow.addEventListener("click", function () {
      window.print();
    });
  }

  /* About dialog */
  var aboutDialog = document.getElementById("about-dialog");
  var aboutClose = document.getElementById("about-close");
  var demoHelp = document.getElementById("demo-help");
  var demoFileAbout = document.getElementById("demo-file-about");

  function openAbout() {
    if (!aboutDialog) {
      return;
    }
    if (typeof aboutDialog.showModal === "function") {
      aboutDialog.showModal();
    } else {
      aboutDialog.setAttribute("open", "");
    }
  }

  function closeAbout() {
    if (!aboutDialog) {
      return;
    }
    if (typeof aboutDialog.close === "function") {
      aboutDialog.close();
    } else {
      aboutDialog.removeAttribute("open");
    }
  }

  if (demoHelp) {
    demoHelp.addEventListener("click", openAbout);
  }
  if (demoFileAbout) {
    demoFileAbout.addEventListener("click", openAbout);
  }
  if (aboutClose) {
    aboutClose.addEventListener("click", closeAbout);
  }

  /* Reset demo */
  var resetButton = document.getElementById("demo-reset");
  if (resetButton) {
    resetButton.addEventListener("click", function () {
      editor.innerHTML = initialDoc;
      leftMargin = 12;
      rightMargin = 12;
      renderMargins();
      setZoom(100);
      if (rulerToggle) {
        rulerToggle.checked = true;
        demoRuler.classList.remove("is-hidden");
      }
      if (wrapToggle) {
        wrapToggle.checked = true;
        demoPage.classList.remove("no-wrap");
      }
      updateWords(false);
      if (demoStatus) {
        demoStatus.textContent = "Ready";
      }
      if (demoTitle) {
        demoTitle.textContent = "Untitled - Padrs";
      }
      selectTab("home", false);
      focusEditor();
      showToast("Demo document reset");
    });
  }

  /* Copy build commands */
  var copyButton = document.getElementById("copy-build");
  var snippet = document.getElementById("build-snippet");
  if (copyButton && snippet) {
    copyButton.addEventListener("click", function () {
      var text = snippet.textContent || "";
      function done() {
        copyButton.textContent = "Copied";
        showToast("Build commands copied");
        window.setTimeout(function () {
          copyButton.textContent = "Copy";
        }, 1800);
      }
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(done, function () {
          fallbackCopy(text);
          done();
        });
      } else {
        fallbackCopy(text);
        done();
      }
    });
  }

  function fallbackCopy(text) {
    var area = document.createElement("textarea");
    area.value = text;
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.appendChild(area);
    area.select();
    try {
      document.execCommand("copy");
    } catch (err) {
      /* Non-fatal. */
    }
    document.body.removeChild(area);
  }

  /* Clicking the backdrop of a dialog closes it */
  [printDialog, aboutDialog].forEach(function (dialog) {
    if (!dialog) {
      return;
    }
    dialog.addEventListener("click", function (event) {
      if (event.target === dialog) {
        if (dialog === printDialog) {
          closePrintPreview();
        } else {
          closeAbout();
        }
      }
    });
  });

  updateWords(false);
  syncFormatState();
  setZoom(100);
})();
