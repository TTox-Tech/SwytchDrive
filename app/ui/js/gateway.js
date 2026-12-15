import { el, button, quiet, busy } from "./ui.js";

const endpoints = { hermes: "127.0.0.1:8642", openclaw: "127.0.0.1:18789" };

// One explicit probe. Never carry a draft secret or a result across providers.
export function gatewayCheck(key) {
  const endpoint = el("code", { className: "quiet" });
  const status = el("small", { role: "status" });
  let selected, revision = 0, lookup = 0;
  const cli = el("small", { role: "status" });
  const install = button("Install", async ev => {
    const current = revision;
    await busy(ev.currentTarget, async () => {
      try {
        await quiet("assistant_install", { which: selected });
        if (revision === current) cli.textContent = "Review the installer in Konsole. When it finishes, recheck the CLI.";
      } catch {
        if (revision === current) cli.textContent = "Could not start installation. Recheck the CLI or use the official guide.";
      }
    });
  });
  const detect = async () => {
    const request = ++lookup;
    const current = revision;
    install.hidden = true;
    cli.textContent = "Looking for the selected CLI…";
    try {
      const [found, supported] = await quiet("assistant_cli", { which: selected });
      if (revision !== current || request !== lookup) return;
      install.hidden = found || !supported;
      cli.textContent = found ? "CLI found. Check the gateway separately."
        : supported ? "CLI not found. Review the latest stable install in Konsole before downloading."
        : "CLI not found. Use the official install guide where the app runs.";
    } catch {
      if (revision === current && request === lookup) cli.textContent = "Could not check the CLI.";
    }
  };
  const recheck = button("Recheck CLI", ev => busy(ev.currentTarget, detect));
  const check = button("Check local port", ev => busy(ev.currentTarget, async () => {
    const current = revision;
    status.textContent = "Checking…";
    try {
      const open = await quiet("agent_port_open", { which: selected });
      if (current === revision) status.textContent = open
        ? "Port open. Verify the service before entering a key. Authentication and model access are untested."
        : "Port unavailable. Start the selected gateway where SwytchDrive runs, or continue without AI.";
    } catch {
      if (current === revision) status.textContent = "Could not check this port.";
    }
  }));
  const field = el("div", { className: "field" }, endpoint, cli,
    el("div", { className: "row" }, install, recheck, check), status, key,
    el("small", {}, "This check sends no key or prompt. When used, a local gateway may forward data to a cloud model. Use a dedicated profile with tools disabled."));
  return { field, select(value) {
    if (selected === value) return;
    selected = value;
    revision++;
    key.value = "";
    status.textContent = "";
    field.hidden = !endpoints[value];
    install.textContent = value === "hermes" ? "Install Hermes" : "Install OpenClaw";
    if (!field.hidden) detect();
    endpoint.textContent = field.hidden ? "" : `http://${endpoints[value]}/v1`;
  }};
}
