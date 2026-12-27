// B193. Only the prefix control can change the destination. Neither an
// absolute path nor a pasted separator in the filename can redirect a post.
export function newPost(folder: string, filename: string) {
  const name = filename.trim();
  const stem = name.replace(/\.md$/i, "").trimEnd();
  const directory = folder.replace(/^\/|\/$/g, "");
  const prefix = directory ? directory + "/" : "";
  let issue = "";
  if (folder.includes("//") || folder.includes("\\") || directory.split("/").some(part => part === "." || part === "..")) {
    issue = "폴더 경로를 확인하세요. 하위 폴더는 /로 구분합니다.";
  } else if (/[/\\]/.test(name)) {
    issue = "파일명만 입력하세요. 폴더는 왼쪽 경로를 눌러 변경할 수 있습니다.";
  } else if (name && (!stem || stem.startsWith("."))) {
    issue = "점으로 시작하지 않는 파일명을 입력하세요.";
  }
  return {
    prefix: prefix || "/",
    stem,
    appendExtension: name === stem,
    path: !issue && stem ? prefix + stem + ".md" : "",
    issue,
  };
}
