// Exercise the pinned provider adapter with synthetic data and no network.
import assert from "node:assert/strict";

const question = "编辑器字体在哪";
const sample = {
  request: "sample",
  question,
  commands: [{ id: "settings.open", title: "定位设置", input: "key" }],
  keys: ["editor.fontSize"],
  focus: "editor",
};
const input = JSON.stringify(sample);
const stub = `globalThis.fetch=async (_,init)=>{
 const body=JSON.parse(init.body);
 if(body.tools.length!==1||body.tools[0].function.name!=="settings_open"||body.messages.at(-1).content!==${JSON.stringify(question)})throw Error();
 return Response.json({choices:[{finish_reason:"tool_calls",message:{role:"assistant",content:null,tool_calls:[{id:"one",type:"function",function:{name:"settings_open",arguments:JSON.stringify({key:"editor.fontSize"})}}]}}]});
};`;
const js = await Bun.file(".otto/adapter.mjs").text();
const p = Bun.spawn([process.execPath, "--no-install", "--no-env-file", "-"], {
  env: {
    EDDIE_OTTO_PROTOCOL: "openai-chat",
    EDDIE_OTTO_MODEL: "test",
    EDDIE_OTTO_URL: "https://example.invalid/v1",
    EDDIE_OTTO_KEY: "synthetic",
  },
  stdin: new Blob([stub, js.replace("await Bun.stdin.text()", JSON.stringify(input))]),
  stdout: "pipe",
  stderr: "ignore",
});
assert.equal(await p.exited, 0);
assert.deepEqual(JSON.parse(await new Response(p.stdout).text()), {
  version: 1,
  request: "sample",
  suggestion: { id: "settings.open", key: "editor.fontSize" },
});
