/** `[METHOD, path, status, schema]` of every answer with a JSON body. */
export function answers(document: object): [string, string, string, object][] {
  const paths = (document as { paths?: Record<string, Record<string, { responses?: Record<string, { content?: Record<string, { schema?: object }> }> }>> }).paths;
  if (typeof paths !== "object" || paths === null) throw new Error("api: the document has no paths");
  const out: [string, string, string, object][] = [];
  for (const [path, item] of Object.entries(paths))
    for (const [method, op] of Object.entries(item)) {
      if (method === "parameters" || method === "summary" || method === "description" || method === "servers") continue;
      for (const [status, response] of Object.entries(op.responses ?? {}))
        if (response.content?.["application/json"]) out.push([method.toUpperCase(), path, status, response.content["application/json"].schema ?? {}]);
    }
  return out;
}

export function answerKey(method: string, path: string, status: string): string {
  return `${method} ${path} ${status}`;
}
