const answer = await fetch('/auth/roblox').catch(() => {});
const { problem } = answer?.ok ? await answer.json() : {};
if (problem) document.querySelector('[role=alert]').textContent = problem;
