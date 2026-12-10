(() => {
  "use strict";

  const state = {
    identity: null,
    contacts: [],
    messages: [],
    relayUrl: "",
    outboxCount: 0,
    selectedId: null,
    query: "",
    busy: false,
  };

  const $ = (id) => document.getElementById(id);
  const timeFormat = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });
  const dayFormat = new Intl.DateTimeFormat(undefined, {
    weekday: "short",
    month: "short",
    day: "numeric",
  });

  document.addEventListener("DOMContentLoaded", init);

  async function init() {
    bindEvents();
    try {
      await refresh();
    } catch (error) {
      toast(error.message, "error");
      $("emptyNote").textContent = "Could not reach the local InTouch service.";
    }
  }

  function bindEvents() {
    $("inviteBtn").addEventListener("click", openInvite);
    $("emptyInviteBtn").addEventListener("click", openInvite);
    $("addContactBtn").addEventListener("click", openAddContact);
    $("emptyAddBtn").addEventListener("click", openAddContact);
    $("settingsBtn").addEventListener("click", openSettings);
    $("syncBtn").addEventListener("click", sync);
    $("refreshBtn").addEventListener("click", async () => {
      await refresh();
      toast("Refreshed.");
    });
    $("searchInput").addEventListener("input", (event) => {
      state.query = event.target.value;
      renderContacts();
    });
    $("composer").addEventListener("submit", (event) => {
      event.preventDefault();
      sendMessage();
    });
    $("messageInput").addEventListener("keydown", (event) => {
      if (event.key === "Enter" && !event.shiftKey) {
        event.preventDefault();
        $("composer").requestSubmit();
      }
    });
    $("messageInput").addEventListener("input", autoSizeComposer);
    $("contactList").addEventListener("click", (event) => {
      const button = event.target.closest("[data-contact-id]");
      if (!button) return;
      state.selectedId = button.dataset.contactId;
      render();
      $("messageInput").focus();
    });
  }

  async function api(path, options = {}) {
    const headers = { "Content-Type": "application/json", ...(options.headers || {}) };
    const response = await fetch(path, { ...options, headers });
    const text = await response.text();
    let body = null;
    if (text) {
      try {
        body = JSON.parse(text);
      } catch {
        body = text;
      }
    }
    if (!response.ok) {
      const message = body && typeof body === "object" && body.error ? body.error : `Request failed (${response.status})`;
      throw new Error(message);
    }
    return body;
  }

  async function refresh() {
    const data = await api("/api/bootstrap");
    state.identity = data.identity;
    state.contacts = data.contacts || [];
    state.messages = data.messages || [];
    state.relayUrl = data.relay_url || "";
    state.outboxCount = data.outbox_count || 0;
    if (!state.selectedId || !contactById(state.selectedId)) {
      state.selectedId = sortedContacts()[0]?.id || null;
    }
    render();
  }

  function render() {
    renderIdentity();
    renderContacts();
    renderConversation();
    renderQueue();
    const selected = contactById(state.selectedId);
    $("emptyState").hidden = Boolean(selected);
    $("messages").hidden = !selected;
    $("messageInput").disabled = !selected;
    $("sendBtn").disabled = !selected;
    $("messageInput").placeholder = selected
      ? `Message ${selected.handle}…`
      : "Select a contact to start messaging";
    $("emptyNote").textContent = state.relayUrl
      ? `Your invitations currently point to ${state.relayUrl}.`
      : "No relay is configured yet.";
    autoSizeComposer();
    scrollToLatest(false);
  }

  function renderIdentity() {
    const identity = state.identity;
    if (!identity) return;
    $("myName").textContent = identity.display_name;
    $("myHandle").textContent = identity.handle;
    $("myId").textContent = shortId(identity.id);
    $("myAvatar").textContent = initials(identity.display_name);
  }

  function renderContacts() {
    const list = $("contactList");
    const query = state.query.trim().toLowerCase();
    const contacts = sortedContacts().filter((contact) => {
      if (!query) return true;
      return [contact.display_name, contact.handle, contact.id].some((value) =>
        String(value).toLowerCase().includes(query),
      );
    });

    if (!state.contacts.length) {
      list.innerHTML = `<div class="contact-empty">No contacts yet.<br>Create an invitation or add one you received.</div>`;
      return;
    }
    if (!contacts.length) {
      list.innerHTML = `<div class="contact-empty">No contacts match “${escapeHtml(state.query)}”.</div>`;
      return;
    }

    list.innerHTML = contacts
      .map((contact) => {
        const last = lastMessageFor(contact.id);
        const preview = last ? `${last.direction === "out" ? "You: " : ""}${truncate(last.body, 42)}` : contact.handle;
        const time = last ? relativeTime(last.created_at) : "";
        return `
          <button class="contact-item" type="button" data-contact-id="${escapeHtml(contact.id)}"
            aria-current="${contact.id === state.selectedId ? "true" : "false"}">
            <div class="avatar avatar-contact" aria-hidden="true">${escapeHtml(initials(contact.display_name))}</div>
            <div class="contact-copy">
              <div class="row">
                <strong>${escapeHtml(contact.display_name)}</strong>
                <time>${escapeHtml(time)}</time>
              </div>
              <span>${escapeHtml(preview)}</span>
            </div>
          </button>`;
      })
      .join("");
  }

  function renderConversation() {
    const selected = contactById(state.selectedId);
    if (!selected) {
      $("conversationTitle").textContent = "Your conversations";
      $("conversationMeta").textContent = "A local-first, end-to-end encrypted space.";
      $("peerAvatar").hidden = true;
      $("messages").innerHTML = "";
      return;
    }

    $("conversationTitle").textContent = selected.display_name;
    $("conversationMeta").textContent = `${selected.handle} · ${shortId(selected.id)}`;
    $("peerAvatar").hidden = false;
    $("peerAvatar").textContent = initials(selected.display_name);

    const messages = state.messages
      .filter((message) => message.peer_id === selected.id)
      .sort((a, b) => new Date(a.created_at) - new Date(b.created_at));

    if (!messages.length) {
      $("messages").innerHTML = `
        <div class="conversation-start">
          <strong>Say hello to ${escapeHtml(selected.handle)}.</strong><br>
          Your message is encrypted on this device before it is queued for delivery.
        </div>`;
      return;
    }

    let previousDay = "";
    const html = [];
    for (const message of messages) {
      const day = dayKey(message.created_at);
      if (day !== previousDay) {
        html.push(`<div class="day-separator">${escapeHtml(dayLabel(message.created_at))}</div>`);
        previousDay = day;
      }
      const outgoing = message.direction === "out";
      const status =
        outgoing && message.status === "queued"
          ? `<span class="queued">queued</span>`
          : "";
      html.push(`
        <div class="message-row ${outgoing ? "out" : "in"}">
          <div class="bubble">
            <div class="bubble-text">${escapeHtml(message.body)}</div>
            <div class="bubble-meta">
              <span>${escapeHtml(timeFormat.format(new Date(message.created_at)))}</span>
              ${status}
            </div>
          </div>
        </div>`);
    }
    $("messages").innerHTML = html.join("");
    scrollToLatest(true);
  }

  function renderQueue() {
    const badge = $("queueBadge");
    badge.hidden = state.outboxCount <= 0;
    badge.textContent = `${state.outboxCount} queued`;
  }

  async function sendMessage() {
    const input = $("messageInput");
    const body = input.value.trim();
    if (!body || !state.selectedId || state.busy) return;
    state.busy = true;
    $("sendBtn").disabled = true;
    try {
      const result = await api("/api/messages", {
        method: "POST",
        body: JSON.stringify({ recipient_id: state.selectedId, body }),
      });
      input.value = "";
      await refresh();
      if (result.delivery?.state === "queued") {
        toast("Message encrypted and queued. Run Sync when the relay is reachable.", "error");
      } else {
        toast("Message sent.");
      }
    } catch (error) {
      toast(error.message, "error");
    } finally {
      state.busy = false;
      $("sendBtn").disabled = !state.selectedId;
      autoSizeComposer();
      input.focus();
    }
  }

  async function sync() {
    if (state.busy) return;
    state.busy = true;
    $("syncBtn").disabled = true;
    try {
      const result = await api("/api/sync", { method: "POST" });
      await refresh();
      const summary = `${result.received} new, ${result.delivered} delivered`;
      if (result.errors?.length) {
        toast(`${summary}. ${result.errors[0]}`, "error");
      } else {
        toast(`Sync complete: ${summary}.`);
      }
    } catch (error) {
      toast(error.message, "error");
    } finally {
      state.busy = false;
      $("syncBtn").disabled = false;
    }
  }

  async function openInvite() {
    try {
      const invite = await api("/api/invite");
      openModal(
        `
        <h2>Invite someone</h2>
        <p>Share this signed link with a person you trust. It points to your relay and expires automatically.</p>
        <label for="inviteLink">Invitation link</label>
        <textarea id="inviteLink" readonly>${escapeHtml(invite.uri)}</textarea>
        <p class="modal-note">
          Relay: ${escapeHtml(invite.relay_url)}<br>
          Expires: ${escapeHtml(new Date(invite.expires_at).toLocaleString())}
        </p>
        <div class="modal-actions">
          <button class="button" type="button" data-close>Close</button>
          <button class="button button-primary" type="button" id="copyInvite">Copy link</button>
        </div>`,
        ({ root }) => {
          const textarea = root.querySelector("#inviteLink");
          textarea.focus();
          textarea.select();
          root.querySelector("#copyInvite").addEventListener("click", async () => {
            await copyText(invite.uri, textarea);
          });
        },
      );
    } catch (error) {
      toast(error.message, "error");
    }
  }

  function openAddContact() {
    openModal(
      `
      <h2>Add a contact</h2>
      <p>Paste a signed <code>intouch://invite/…</code> link. InTouch verifies the signature before saving the contact.</p>
      <label for="contactLink">Invitation link</label>
      <textarea id="contactLink" placeholder="intouch://invite/…"></textarea>
      <div class="modal-actions">
        <button class="button" type="button" data-close>Cancel</button>
        <button class="button button-primary" type="button" id="addContactSubmit">Add contact</button>
      </div>`,
      ({ root, close }) => {
        const textarea = root.querySelector("#contactLink");
        textarea.focus();
        root.querySelector("#addContactSubmit").addEventListener("click", async () => {
          const link = textarea.value.trim();
          if (!link) {
            toast("Paste an invitation link first.", "error");
            return;
          }
          const button = root.querySelector("#addContactSubmit");
          button.disabled = true;
          try {
            const contact = await api("/api/contacts", {
              method: "POST",
              body: JSON.stringify({ link }),
            });
            close();
            await refresh();
            state.selectedId = contact.id;
            render();
            toast(`Added ${contact.handle}.`);
          } catch (error) {
            toast(error.message, "error");
          } finally {
            button.disabled = false;
          }
        });
      },
    );
  }

  function openSettings() {
    openModal(
      `
      <h2>Relay settings</h2>
      <p>Your relay stores encrypted envelopes while recipients are offline. It cannot read message contents.</p>
      <label for="relayUrl">Relay URL</label>
      <input id="relayUrl" type="url" value="${escapeHtml(state.relayUrl)}" placeholder="https://relay.example">
      <div class="modal-actions">
        <button class="button" type="button" data-close>Cancel</button>
        <button class="button button-primary" type="button" id="saveRelay">Save relay</button>
      </div>`,
      ({ root, close }) => {
        const input = root.querySelector("#relayUrl");
        input.focus();
        root.querySelector("#saveRelay").addEventListener("click", async () => {
          const url = input.value.trim();
          if (!url) {
            toast("Relay URL cannot be empty.", "error");
            return;
          }
          const button = root.querySelector("#saveRelay");
          button.disabled = true;
          try {
            await api("/api/relay", {
              method: "PUT",
              body: JSON.stringify({ url }),
            });
            close();
            await refresh();
            toast("Relay updated. New invitations will use it.");
          } catch (error) {
            toast(error.message, "error");
          } finally {
            button.disabled = false;
          }
        });
      },
    );
  }

  function openModal(content, onMount) {
    const root = $("modalRoot");
    root.hidden = false;
    root.innerHTML = `<div class="modal" role="dialog" aria-modal="true">${content}</div>`;
    const close = () => {
      root.hidden = true;
      root.innerHTML = "";
      document.removeEventListener("keydown", onKey);
    };
    const onKey = (event) => {
      if (event.key === "Escape") close();
    };
    document.addEventListener("keydown", onKey);
    root.onclick = (event) => {
      if (event.target === root) close();
    };
    root.querySelectorAll("[data-close]").forEach((button) => {
      button.addEventListener("click", close);
    });
    const focusTarget = root.querySelector("textarea, input, button");
    if (focusTarget) {
      setTimeout(() => focusTarget.focus(), 0);
    }
    if (onMount) onMount({ root, close });
  }

  async function copyText(text, fallbackElement) {
    try {
      await navigator.clipboard.writeText(text);
      toast("Copied to clipboard.");
    } catch {
      if (fallbackElement) {
        fallbackElement.focus();
        fallbackElement.select();
        try {
          document.execCommand("copy");
          toast("Copied to clipboard.");
          return;
        } catch {
          // Fall through to the error toast.
        }
      }
      toast("Could not copy automatically. Select the text and copy it.", "error");
    }
  }

  let toastTimer = null;
  function toast(message, type = "info") {
    const element = $("toast");
    element.textContent = message;
    element.className = `toast${type === "error" ? " error" : ""}`;
    element.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      element.hidden = true;
    }, type === "error" ? 5200 : 3200);
  }

  function autoSizeComposer() {
    const input = $("messageInput");
    input.style.height = "auto";
    input.style.height = `${Math.min(input.scrollHeight, 160)}px`;
  }

  function scrollToLatest(smooth) {
    const messages = $("messages");
    if (messages.hidden) return;
    messages.scrollTo({ top: messages.scrollHeight, behavior: smooth ? "smooth" : "auto" });
  }

  function sortedContacts() {
    return [...state.contacts].sort((a, b) => {
      const aLast = lastMessageFor(a.id);
      const bLast = lastMessageFor(b.id);
      if (aLast && bLast) {
        return new Date(bLast.created_at) - new Date(aLast.created_at);
      }
      if (aLast) return -1;
      if (bLast) return 1;
      return a.display_name.localeCompare(b.display_name);
    });
  }

  function lastMessageFor(id) {
    let latest = null;
    for (const message of state.messages) {
      if (message.peer_id !== id) continue;
      if (!latest || new Date(message.created_at) > new Date(latest.created_at)) {
        latest = message;
      }
    }
    return latest;
  }

  function contactById(id) {
    return state.contacts.find((contact) => contact.id === id) || null;
  }

  function relativeTime(value) {
    const date = new Date(value);
    const now = new Date();
    if (date.toDateString() === now.toDateString()) {
      return timeFormat.format(date);
    }
    return new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric" }).format(date);
  }

  function dayKey(value) {
    return new Date(value).toDateString();
  }

  function dayLabel(value) {
    const date = new Date(value);
    const now = new Date();
    if (date.toDateString() === now.toDateString()) return "Today";
    const yesterday = new Date(now);
    yesterday.setDate(now.getDate() - 1);
    if (date.toDateString() === yesterday.toDateString()) return "Yesterday";
    return dayFormat.format(date);
  }

  function initials(value) {
    const parts = String(value || "?")
      .replace(/^@/, "")
      .split(/[\s._-]+/)
      .filter(Boolean);
    if (!parts.length) return "?";
    if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
    return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
  }

  function shortId(value) {
    const text = String(value || "");
    if (text.length <= 20) return text;
    return `${text.slice(0, 12)}…${text.slice(-5)}`;
  }

  function truncate(value, length) {
    const text = String(value || "").replace(/\s+/g, " ").trim();
    return text.length > length ? `${text.slice(0, length - 1)}…` : text;
  }

  function escapeHtml(value) {
    return String(value ?? "")
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;")
      .replaceAll('"', "&quot;")
      .replaceAll("'", "&#039;");
  }
})();
