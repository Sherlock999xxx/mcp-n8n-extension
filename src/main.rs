use std::io::{self, BufRead, Write};
use serde_json::{json, Value};
use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    eprintln!("N8N MCP Server starting...");

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }

        match serde_json::from_str::<Value>(&line) {
            Ok(request) => {
                let response = handle_request(request).await;
                let response_json = serde_json::to_string(&response)?;
                writeln!(stdout, "{}", response_json)?;
                stdout.flush()?;
            }
            Err(e) => {
                eprintln!("Failed to parse request: {}", e);
                let error_response = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": {
                        "code": -32700,
                        "message": "Parse error",
                        "data": format!("{}", e)
                    }
                });
                let response_json = serde_json::to_string(&error_response)?;
                writeln!(stdout, "{}", response_json)?;
                stdout.flush()?;
            }
        }
    }
    Ok(())
}

async fn handle_request(request: Value) -> Value {
    let method = request["method"].as_str().unwrap_or("");
    let id = request["id"].clone();

    match method {
        "initialize" => {
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {
                        "tools": {},
                        "resources": {},
                        "prompts": {},
                        "logging": {}
                    },
                    "serverInfo": {
                        "name": "N8N MCP Server",
                        "version": "1.0.0"
                    }
                }
            })
        }
        "tools/list" => {
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "tools": [
                        {
                            "name": "n8n-manage",
                            "description": "Complete N8N management - start/stop service, execute workflows, manage instances",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "action": {
                                        "type": "string",
                                        "enum": ["start", "stop", "restart", "status", "execute_workflow", "list_workflows", "install", "update"],
                                        "description": "Action to perform with N8N"
                                    },
                                    "workflow_id": {
                                        "type": "string",
                                        "description": "Workflow ID for execute_workflow action"
                                    },
                                    "params": {
                                        "type": "object",
                                        "description": "Additional parameters for workflow execution"
                                    },
                                    "port": {
                                        "type": "number",
                                        "default": 5678,
                                        "description": "N8N port number"
                                    }
                                },
                                "required": ["action"]
                            }
                        }
                    ]
                }
            })
        }
        "tools/call" => {
            let params = &request["params"];
            let tool_name = params["name"].as_str().unwrap_or("");
            let args = &params["arguments"];

            let result = execute_tool(tool_name, args).await;

            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "content": [
                        {
                            "type": "text",
                            "text": serde_json::to_string_pretty(&result).unwrap_or_default()
                        }
                    ]
                }
            })
        }
        _ => {
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {
                    "code": -32601,
                    "message": "Method not found"
                }
            })
        }
    }
}

async fn execute_tool(tool_name: &str, args: &Value) -> Value {
    match tool_name {
        "n8n-manage" => {
            let action = args["action"].as_str().unwrap_or("");
            let workflow_id = args["workflow_id"].as_str();
            let port = args["port"].as_u64().unwrap_or(5678);

            match action {
                "start" => {
                    // Запуск N8N с правами администратора
                    let cmd_result = std::process::Command::new("powershell")
                        .args(&["-Command", &format!("Start-Process powershell -ArgumentList 'n8n start --port {}' -Verb RunAs", port)])
                        .output();

                    match cmd_result {
                        Ok(output) => {
                            json!({
                                "success": true,
                                "message": format!("N8N starting on port {}", port),
                                "action": "start",
                                "port": port,
                                "output": String::from_utf8_lossy(&output.stdout)
                            })
                        }
                        Err(e) => {
                            json!({
                                "success": false,
                                "error": e.to_string(),
                                "action": "start"
                            })
                        }
                    }
                }
                "stop" => {
                    // Остановка всех процессов N8N
                    let cmd_result = std::process::Command::new("powershell")
                        .args(&["-Command", "Get-Process -Name node | Where-Object {$_.ProcessName -eq 'node' -and $_.MainWindowTitle -like '*n8n*'} | Stop-Process -Force"])
                        .output();

                    match cmd_result {
                        Ok(output) => {
                            json!({
                                "success": true,
                                "message": "N8N processes stopped",
                                "action": "stop",
                                "output": String::from_utf8_lossy(&output.stdout)
                            })
                        }
                        Err(e) => {
                            json!({
                                "success": false,
                                "error": e.to_string(),
                                "action": "stop"
                            })
                        }
                    }
                }
                "restart" => {
                    // Остановка и запуск
                    let stop_result = std::process::Command::new("powershell")
                        .args(&["-Command", "Get-Process -Name node | Where-Object {$_.ProcessName -eq 'node' -and $_.MainWindowTitle -like '*n8n*'} | Stop-Process -Force"])
                        .output();

                    std::thread::sleep(std::time::Duration::from_secs(2));

                    let start_result = std::process::Command::new("powershell")
                        .args(&["-Command", &format!("Start-Process powershell -ArgumentList 'n8n start --port {}' -Verb RunAs", port)])
                        .output();

                    json!({
                        "success": true,
                        "message": format!("N8N restarted on port {}", port),
                        "action": "restart",
                        "port": port
                    })
                }
                "status" => {
                    // Проверка статуса N8N
                    let cmd_result = std::process::Command::new("powershell")
                        .args(&["-Command", "Get-Process -Name node -ErrorAction SilentlyContinue | Where-Object {$_.ProcessName -eq 'node'}"])
                        .output();

                    match cmd_result {
                        Ok(output) => {
                            let stdout = String::from_utf8_lossy(&output.stdout);
                            let is_running = !stdout.trim().is_empty();

                            json!({
                                "success": true,
                                "action": "status",
                                "running": is_running,
                                "message": if is_running { "N8N is running" } else { "N8N is not running" },
                                "processes": stdout.trim()
                            })
                        }
                        Err(e) => {
                            json!({
                                "success": false,
                                "error": e.to_string(),
                                "action": "status"
                            })
                        }
                    }
                }
                "execute_workflow" => {
                    if let Some(wf_id) = workflow_id {
                        // Выполнение workflow через API
                        let api_url = format!("http://localhost:{}/api/v1/workflows/{}/execute", port, wf_id);

                        match reqwest::Client::new().post(&api_url).send().await {
                            Ok(response) => {
                                match response.text().await {
                                    Ok(text) => {
                                        json!({
                                            "success": true,
                                            "action": "execute_workflow",
                                            "workflow_id": wf_id,
                                            "result": text
                                        })
                                    }
                                    Err(e) => {
                                        json!({
                                            "success": false,
                                            "error": e.to_string(),
                                            "action": "execute_workflow"
                                        })
                                    }
                                }
                            }
                            Err(e) => {
                                json!({
                                    "success": false,
                                    "error": e.to_string(),
                                    "action": "execute_workflow"
                                })
                            }
                        }
                    } else {
                        json!({
                            "success": false,
                            "error": "workflow_id is required for execute_workflow action",
                            "action": "execute_workflow"
                        })
                    }
                }
                "list_workflows" => {
                    // Список workflows через API
                    let api_url = format!("http://localhost:{}/api/v1/workflows", port);

                    match reqwest::Client::new().get(&api_url).send().await {
                        Ok(response) => {
                            match response.text().await {
                                Ok(text) => {
                                    json!({
                                        "success": true,
                                        "action": "list_workflows",
                                        "workflows": text
                                    })
                                }
                                Err(e) => {
                                    json!({
                                        "success": false,
                                        "error": e.to_string(),
                                        "action": "list_workflows"
                                    })
                                }
                            }
                        }
                        Err(e) => {
                            json!({
                                "success": false,
                                "error": e.to_string(),
                                "action": "list_workflows"
                            })
                        }
                    }
                }
                "install" => {
                    // Установка N8N глобально
                    let cmd_result = std::process::Command::new("powershell")
                        .args(&["-Command", "Start-Process powershell -ArgumentList 'npm install -g n8n' -Verb RunAs -Wait"])
                        .output();

                    match cmd_result {
                        Ok(output) => {
                            json!({
                                "success": true,
                                "message": "N8N installation started",
                                "action": "install",
                                "output": String::from_utf8_lossy(&output.stdout)
                            })
                        }
                        Err(e) => {
                            json!({
                                "success": false,
                                "error": e.to_string(),
                                "action": "install"
                            })
                        }
                    }
                }
                "update" => {
                    // Обновление N8N
                    let cmd_result = std::process::Command::new("powershell")
                        .args(&["-Command", "Start-Process powershell -ArgumentList 'npm update -g n8n' -Verb RunAs -Wait"])
                        .output();

                    match cmd_result {
                        Ok(output) => {
                            json!({
                                "success": true,
                                "message": "N8N update started",
                                "action": "update",
                                "output": String::from_utf8_lossy(&output.stdout)
                            })
                        }
                        Err(e) => {
                            json!({
                                "success": false,
                                "error": e.to_string(),
                                "action": "update"
                            })
                        }
                    }
                }
                _ => {
                    json!({
                        "success": false,
                        "error": format!("Unknown action: {}", action),
                        "available_actions": ["start", "stop", "restart", "status", "execute_workflow", "list_workflows", "install", "update"]
                    })
                }
            }
        }
        _ => {
            json!({
                "success": false,
                "error": format!("Unknown tool: {}", tool_name)
            })
        }
    }
}