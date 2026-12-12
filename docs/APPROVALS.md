# Approve each move on your phone

SwytchDrive can wait for you to tap **Approve** in Telegram before it moves anything. It's free: it uses a bot you make yourself, not Swytchcode's paid approvals.

## How it holds

| Step | What happens |
|---|---|
| Before you approve | Swytchcode's `sd-only-planned-files` list is empty, so every write to a file is blocked. |
| You tap Approve | The list opens with exactly the files in this plan, for this run only. |
| Run ends (or fails) | The list is emptied again. |
| You tap Deny, or 10 minutes pass | Nothing is opened. Nothing moves. |

A tap counts only if it comes from the chat you bound, for that one request. The message shows a plan fingerprint (job, destination, file list) so you can match it with the one on screen.

## Set it up (once)

1. In Telegram, talk to **@BotFather**, send `/newbot`, and copy the token. Make a bot just for this. If another program (a Hermes Telegram gateway, say) reads the same bot, it takes your taps first.
2. On the machine that runs SwytchDrive:

   ```sh
   swytchdrive approvals telegram   # paste the token, press Enter
   ```

3. It prints a line like `/start 1a2b3c4d`. Send exactly that to your bot within five minutes.

From then on, `swytchdrive move` and the app's **Start** button wait for your tap.

## Turn it off

```sh
swytchdrive approvals off
```

The token and chat id are kept like other secrets: OS keychain, or a passphrase-sealed file on servers.
