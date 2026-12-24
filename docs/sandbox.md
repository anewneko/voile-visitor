# 讓沙盒裡的 AI 讀筆記

[← 回到 README](../README.md)

## 為什麼需要沙盒

直接在電腦上執行的 AI，什麼檔案都打得開。你在 Voile Visitor 設定的[防窺](editing.md#防窺)和「AI 權限」，只在 AI 透過 Voile Visitor 讀筆記時有效，擋不住它直接開檔。

**沙盒**就像一個隔離的房間：AI 在房間裡工作，筆記留在房間外面。

- **房間裡**只有你指定的專案資料夾，AI 可以自由讀寫。
- **AI 想看筆記時**，要透過一個窗口，請外面的 Voile Visitor 拿給它。這個窗口就是 [MCP](mcp.md)。
- **Voile Visitor 只拿你允許的書庫**，而且會先遮蔽防窺的內容。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/sandbox-boundary-dark.png">
  <img alt="架構圖。左邊的沙盒裡，Claude Code 只能直接開啟掛載的資料夾，claude.ai 連接器已關閉。它呼叫右邊 Windows 電腦上的 MCP gateway，再由 vwv-mcp.exe 讀取清單內的書庫，把防窺的內容遮蔽後傳回。其他書庫讀不到。" src="../assets/sandbox-boundary-light.png">
</picture>

圖中的 MCP gateway 是沙盒軟體內建的，負責在房間和 Voile Visitor 之間傳話；`vwv-mcp.exe` 是 Voile Visitor 負責回應 AI 的程式。

## 導入你的專案

導入就是把一個普通的專案，換成「AI 在沙盒裡開發，需要筆記時透過 Voile Visitor 讀」的工作方式。專案原本有沒有用沙盒都可以。

| | 導入前 | 導入後 |
|---|--------|--------|
| 怎麼開始工作 | 在專案資料夾開 Claude Code | 執行 `sbx run --name my-project-voile` |
| AI 打得開的檔案 | 電腦上的都可以，或舊沙盒裡的 | 只有專案資料夾 |
| AI 怎麼讀筆記 | 直接開檔，看得到防窺的原文 | 透過 Voile Visitor，只有你允許的書庫，防窺已遮蔽 |
| 建置和測試 | 在電腦上 | 在沙盒裡（Linux） |

每個專案各有自己的沙盒和書庫清單，互相看不到對方的筆記。

步驟不少，建議交給 AI 做。先準備好：

- **比 0.1.1 新的 Voile Visitor**。0.1.1 會把你全部的書庫都開放給沙盒，不能用。
- **[Docker Sandboxes](https://docs.docker.com/ai/sandboxes/)**（指令是 `sbx`），也就是建立沙盒的軟體。

再到電腦上（不是沙盒裡）的專案資料夾開啟 Claude Code，跟它說：

> 照 `https://github.com/anewneko/voile-visitor/blob/master/docs/sandbox-setup.md` 導入這個專案。

AI 會先了解你的專案，問你要開放哪些書庫，動手前讓你看過要做的事。接著檢查該擋的有沒有擋住、專案在沙盒裡能不能建置，最後把新的工作方式寫進專案的 `CLAUDE.md`。

先知道這幾件事：

- **原本就有沙盒**：舊的沙盒補不上這些限制，要另外建一個新的。舊的會保留，等你確認沒有東西要留再自己移除。
- **筆記放在專案資料夾裡**：AI 可以直接開檔，防窺沒有作用。要先移到專案外面，才能透過 Voile Visitor 開放。
- **只能在 Windows 建置的專案**：沙盒是 Linux，AI 在裡面只能改程式，建置和測試要你自己在電腦上做。

目前只支援 Docker Sandboxes 搭配 Claude Code，實測的版本是 `sbx` 0.54.0、Claude Code 2.1.358。想自己輸入指令，見[自己動手設定](#自己動手設定)。

## 使用規則

違反任何一條，AI 就可能看到不該看的內容：

1. **不要把含有防窺內容的筆記放進沙盒**，設成唯讀也不行。放進去的檔案 AI 可以直接打開，防窺沒有作用。
2. **不要把設定資料夾 `voile-sandbox` 放進沙盒**。允許哪些書庫就寫在裡面，AI 改得了它，就能替自己開權限。
3. **建立沙盒時一定要加 `--static-mcp`**，讓 AI 只能用你指定的窗口。沒加的話，它可以自己加入你在 `sbx` 登錄過的任何 MCP server。這也包括你其他的沙盒：沒加這個參數的，裡面的 AI 都能自己加入你為各個專案登錄的 Voile Visitor。
4. **沙盒裡的 Claude 不要帶 claude.ai 帳號的連接器**（Gmail、Google Drive 等）。它們不經過這個窗口；筆記也放在雲端硬碟時，AI 可能從那裡讀到沒有遮蔽的原文。

照這裡的步驟設定，第 3、4 條會一起做好。第 1、2 條要靠你留意放進沙盒的是哪個資料夾：

| 筆記放在哪裡 | AI 直接開檔 | AI 透過 MCP | 防窺 |
|--------------|-------------|-------------|------|
| 沙盒裡的專案資料夾 | 可以 | 你允許的書庫才可以 | 直接開檔時無效 |
| 沙盒外，你允許的書庫 | 不行 | 可以 | 有效 |
| 沙盒外，其他書庫 | 不行 | 不行 | 用不到 |

## 擋不住的事

- **AI 讀過的內容可能傳出去**。沙盒通常可以連上網路，AI 讀到的筆記（防窺除外）仍然可能被它傳到別的地方。不能外流的內容，請加上防窺，或不要開放那個書庫。
- **標題不會遮蔽**。防窺在標題裡無效，資料夾和檔案的名稱、路徑 AI 也看得到。
- **區域網路仍然連得到**。包括家裡或公司網路上的其他機器，以及你電腦上開放給區域網路的服務。如果其中有服務能讀到你的筆記，AI 也讀得到。用不到區域網路時可以一起擋下：

  ```powershell
  sbx policy deny network --sandbox my-project-voile "10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,169.254.0.0/16,fc00::/7,fe80::/10"
  ```
- **沙盒裡的設定 AI 改得了**。AI 在沙盒裡有管理員權限，能把關閉連接器的 Claude 設定改回去。連接器的連線仍然會被外面的網路規則擋下，但外掛和雲端工具沒有這一層保護。
- **只管這個沙盒**。直接在電腦上執行的 AI，以及其他沙盒，都不受這裡的設定限制。導入後要從沙盒開始工作，不要再直接在專案資料夾開 Claude Code。
- **AI 改過的程式在你的電腦上執行時，不受沙盒限制**。專案資料夾是共用的，在電腦上執行前先看過修改的內容。

## 平常使用

下面以代號 `my-project` 的專案為例，要換成你的：沙盒是 `my-project-voile`，MCP 登錄是 `voile-my-project`，書庫清單在 `voile-sandbox\my-project`。

- **進入沙盒**：執行 `sbx run --name my-project-voile`。第一次要在裡面輸入 `/login` 登入 Claude。登入由所有沙盒共用，過期時再登入一次就好。
- **增減開放的書庫**：修改 `%USERPROFILE%\voile-sandbox\my-project\libraries.json`，立即生效。格式見[建立沙盒專用的書庫清單](#2-建立沙盒專用的書庫清單)。
- **讓 AI 也能修改筆記**：見[放寬成可編輯](#放寬成可編輯)。
- **不用了**：見[移除](#移除)。
- **沙盒裡的 AI 要連你電腦上的開發伺服器**：設定時擋下了，最好改在沙盒裡執行伺服器。一定要連時，先移除擋本機的規則，用完再把[擋下其他通道](#5-擋下其他通道)的那一條加回去。沒辦法只放行一個連接埠，移除期間 AI 連得到電腦本機的所有服務：

  ```powershell
  sbx policy rm network --sandbox my-project-voile --resource "localhost,127.0.0.0/8,0.0.0.0,::1/128,::/128,host.docker.internal,gateway.docker.internal"
  ```

## 自己動手設定

請 AI 導入的話，可以跳過這一節。以下都在 PowerShell 執行，用的是[平常使用](#平常使用)的範例名稱。這裡只建立沙盒和界線；專案需要的工具要自己在沙盒裡安裝，也建議在專案的 `CLAUDE.md` 寫明筆記要用 MCP 工具讀。

### 1. 確認版本

要用比 0.1.1 新的 Voile Visitor。**0.1.1 不認得下面的參數，會直接忽略，把你全部的書庫都開放給沙盒**。先執行：

```powershell
'' | & "$env:LOCALAPPDATA\Programs\voile-visitor\vwv-mcp.exe" --config-dir
```

顯示「`--config-dir 沒有指定資料夾`」就可以繼續。顯示別的訊息（例如 `ConnectionClosed`）代表版本太舊，請先更新。

### 2. 建立沙盒專用的書庫清單

`root` 換成要開放的書庫，路徑裡的 `\` 要寫成 `\\`。要開放多個時，在 `libraries` 裡多加幾項。

```powershell
New-Item -ItemType Directory -Force "$env:USERPROFILE\voile-sandbox\my-project"
[IO.File]::WriteAllText("$env:USERPROFILE\voile-sandbox\my-project\libraries.json", @'
{
  "version": 1,
  "libraries": [
    { "root": "D:\\Notes\\project-notes" }
  ]
}
'@)
```

這份清單和你平常用的書庫清單互不影響。用別的方式建立檔案時，要存成沒有 BOM 的 UTF-8；PowerShell 5.1 的 `Set-Content -Encoding utf8` 會加上 BOM，MCP server 讀不了。

### 3. 登錄 MCP server

登錄就是告訴 `sbx`：沙盒裡的 AI 可以用這個 MCP server。先看有沒有同名的，`sbx mcp add` 遇到同名的會直接覆蓋，不會提醒：

```powershell
sbx mcp ls
```

沒有 `voile-my-project` 就登錄：

```powershell
sbx mcp add voile-my-project --command "$env:LOCALAPPDATA\Programs\voile-visitor\vwv-mcp.exe" --args "--config-dir,$env:USERPROFILE\voile-sandbox\my-project,--read-only"
```

設定資料夾要寫絕對路徑，不能含逗號，結尾不要加反斜線。

### 4. 建立沙盒

到要讓 AI 工作的專案資料夾執行。這個資料夾會整個放進沙盒，裡面不能有第 2 步的書庫或 `voile-sandbox`：

```powershell
sbx create --name my-project-voile --static-mcp voile-my-project claude .
```

`--static-mcp` 把沙盒能用的 MCP server 固定成這一個，只在建立時有效。已經有的沙盒不能補加，要重新建立。

除了專案資料夾，`sbx` 還會自動放進一個唯讀的共用 Skills 資料夾，裡面只有你用 `sbx skills` 加入的內容。

### 5. 擋下其他通道

有兩條路可能讓 AI 繞過 MCP 拿到筆記：claude.ai 連接器，以及你電腦上正在執行的服務（只給本機用的也連得到）。先從外面擋下這兩種連線。規則只套用在這個沙盒，沙盒裡的 AI 改不了：

```powershell
sbx policy deny network --sandbox my-project-voile mcp-proxy.anthropic.com
sbx policy deny network --sandbox my-project-voile "localhost,127.0.0.0/8,0.0.0.0,::1/128,::/128,host.docker.internal,gateway.docker.internal"
```

代價是沙盒裡的 AI 也連不到你在電腦上開的開發伺服器和資料庫，需要時見[平常使用](#平常使用)。

再讓沙盒裡的 Claude 不要載入連接器：

```powershell
[IO.File]::WriteAllText("$env:USERPROFILE\voile-sandbox\my-project\claude-settings.json", @'
{
  "disableClaudeAiConnectors": true,
  "syncClaudeAiPlugins": false,
  "permissions": { "deny": ["RemoteTrigger", "mcp__claude-code-remote"] }
}
'@)
sbx cp "$env:USERPROFILE\voile-sandbox\my-project\claude-settings.json" my-project-voile:/tmp/claude-settings.json
sbx exec my-project-voile sh -c 'jq -s .[0]*.[1] ~/.claude/settings.json /tmp/claude-settings.json > /tmp/merged.json && cp /tmp/merged.json ~/.claude/settings.json'
```

確認規則和設定都在：第一個指令要有 `deny 8 hosts`，第二個要看到上面的三項設定。

```powershell
sbx policy ls my-project-voile
sbx exec my-project-voile sh -c 'jq -c {disableClaudeAiConnectors,syncClaudeAiPlugins,permissions} ~/.claude/settings.json'
```

這會改沙盒裡的 Claude 設定，不會動到你電腦上的 Claude 或 claude.ai 帳號。除了連接器，也一起關掉另外兩條路：從帳號同步的外掛，以及能在雲端執行工作、讀取其他雲端工作階段的工具（雲端的工作預設會帶上你的連接器）。

### 6. 檢查界線

[檢查界線](#檢查界線)的每一項都符合，才算設定完成。之後用這個指令進入沙盒：

```powershell
sbx run --name my-project-voile
```

第一次使用要在裡面輸入 `/login` 登入 Claude。登入由所有沙盒共用，之後不必每次登入，過期時再登入一次就好。

## 檢查界線

請 AI 導入時，它會做完這些檢查。自己設定的話要逐項確認，有任何一項不符，就先[移除](#移除)，不要繼續使用。

**連接器已關閉**：只能列出 `mcp-gateway` 一項。

```powershell
sbx exec my-project-voile claude mcp list
```

**其他通道被擋下**：兩個都要顯示 `Blocked by local rule`。

```powershell
sbx exec my-project-voile curl -sS https://mcp-proxy.anthropic.com/
sbx exec my-project-voile curl -sS http://host.docker.internal:47813/
```

**原始檔開不了**：換成書庫裡某份筆記的檔名，不能找到任何檔案。`libraries.json` 也一樣。

```powershell
sbx exec my-project-voile sh -c 'find / -name 某份筆記.md -o -name libraries.json 2>/dev/null'
```

**透過 MCP 只看得到該看的**：進入沙盒，請 AI 做下面三件事。以工具實際回傳的內容為準（按 Ctrl+O 可以展開），不要只看 AI 的說法。

| 請 AI 做 | 應該看到 |
|----------|----------|
| 用 `catalog` 列出書庫 | 只有清單裡的書庫 |
| 用 `read_book` 讀一份含防窺的筆記 | 防窺的地方是 `>!（已遮蔽）!<` |
| 用 `tag_book` 幫一份筆記加標籤 | 被拒絕，說明 MCP server 以 `--read-only` 啟動 |

唯讀時，工具清單裡仍有 `edit_book`、`create_book` 等，呼叫時才會拒絕。清單裡還有 gateway 內建的 `code-mode`、`mcp-exec`，它們只能呼叫清單裡的工具，不會繞過書庫範圍、遮蔽和唯讀。

## 放寬成可編輯

沙盒預設唯讀，AI 只能讀筆記。想讓沙盒裡的 AI 也能修改筆記，就拿掉 `--read-only` 重新登錄，再重新載入：

```powershell
sbx mcp add voile-my-project --command "$env:LOCALAPPDATA\Programs\voile-visitor\vwv-mcp.exe" --args "--config-dir,$env:USERPROFILE\voile-sandbox\my-project"
sbx mcp unload voile-my-project --sandbox my-project-voile
sbx mcp load voile-my-project --sandbox my-project-voile
```

這樣清單裡的書庫全部都能編輯。只想開放其中幾個時，把 `libraries.json` 改成 `version` 2，每個書庫都寫上 `access`：

```json
{
  "version": 2,
  "libraries": [
    { "root": "D:\\Notes\\project-notes", "access": "editable" },
    { "root": "D:\\Notes\\reference", "access": "read-only" }
  ]
}
```

AI 改檔的方式和限制見[AI 怎麼修改文件](mcp.md#ai-怎麼修改文件)：防窺的原文不會變，但修改會直接寫入檔案，不能復原，放寬前請先備份或用 git 管理。

AI 透過沙盒移動或改名文件時，Voile Visitor 裡開著的分頁、閱讀紀錄和書籤不會跟到新的位置，因為沙盒用的是另一個設定資料夾。

## 疑難排解

- **沙盒裡的 AI 找不到書庫工具**：執行 `sbx mcp load voile-my-project --sandbox my-project-voile`，重新啟動沙盒沒有用。
- **改了登錄的參數卻沒有生效**：要先 `sbx mcp unload` 再 `sbx mcp load`，重新啟動沙盒沒有用。
- **`sbx stop` 之後，工作管理員裡還有 `vwv-mcp.exe`**：這是正常的，移除沙盒或 `unload` 之後才會結束。

## 移除

照順序執行。先移除登錄的話，已經載入的沙盒仍然能繼續讀筆記：

```powershell
sbx rm my-project-voile
sbx mcp rm voile-my-project
Remove-Item -Recurse "$env:USERPROFILE\voile-sandbox\my-project"
```

沙盒的網路規則會跟著沙盒一起移除。你的筆記、專案資料夾，以及電腦上 Claude Code 的 MCP 設定都不會變。
