// macOS Accessibility fallback for Arthur GUI acceptance. Requires normal OS permissions.
// Build: swiftc tools/arthur_gui_ax.swift -o /tmp/arthur-ax
// Usage: /tmp/arthur-ax PID dump | windows | press INDEX | focus INDEX | set INDEX VALUE
// Read a fresh dump before each action and verify the resulting UI afterward.
import Foundation
import ApplicationServices
import AppKit
import CoreGraphics
guard CommandLine.arguments.count >= 2, let pid = pid_t(CommandLine.arguments[1]) else {
    fputs("Usage: arthur-ax PID dump|windows|press|focus|set [INDEX] [VALUE]\n", stderr)
    exit(2)
}
func attr(_ e: AXUIElement, _ key: String) -> CFTypeRef? { var v: CFTypeRef?; return AXUIElementCopyAttributeValue(e,key as CFString,&v) == .success ? v : nil }
var nodes: [AXUIElement] = []
func walk(_ e: AXUIElement, _ depth: Int) {
    if depth > 35 || nodes.count > 12000 { return }
    nodes.append(e)
    if let children = attr(e,kAXChildrenAttribute) as? [AXUIElement] { for child in children { walk(child,depth+1) } }
}
if let windows = attr(AXUIElementCreateApplication(pid),kAXWindowsAttribute) as? [AXUIElement] { for window in windows { walk(window,0) } }
let action = CommandLine.arguments.count > 2 ? CommandLine.arguments[2] : "dump"
if action == "dump" {
 for (i,e) in nodes.enumerated() {
  let role = attr(e,kAXRoleAttribute) as? String ?? ""
  let name = (attr(e,kAXTitleAttribute) as? String) ?? (attr(e,kAXDescriptionAttribute) as? String) ?? ""
  let secure = role == "AXSecureTextField" || (attr(e,kAXSubroleAttribute) as? String) == "AXSecureTextField"
  let value = secure ? "<secure>" : (attr(e,kAXValueAttribute).map { String(describing:$0) } ?? "")
  if !name.isEmpty || !value.isEmpty || role == "AXTextField" || role == "AXTextArea" {
   print("\(i) \(role) | \(name.replacingOccurrences(of:"\n",with:" ")) | \(value.prefix(1800))")
  }
 }
} else if action == "windows" {
 let ws = CGWindowListCopyWindowInfo([.optionOnScreenOnly,.excludeDesktopElements],kCGNullWindowID) as? [[String:Any]] ?? []
 for w in ws where w[kCGWindowOwnerPID as String] as? Int == Int(pid) { print(w) }
} else {
 guard ["press", "focus", "set"].contains(action), CommandLine.arguments.count >= 4,
       let index = Int(CommandLine.arguments[3]), action != "set" || CommandLine.arguments.count >= 5 else {
     fputs("Invalid action or missing arguments.\n", stderr)
     exit(2)
 }
 guard nodes.indices.contains(index) else {
     fputs("UI changed or accessibility tree is not ready; read a fresh dump before acting.\n", stderr)
     exit(3)
 }
 let e = nodes[index]
 if action == "press" { print(AXUIElementPerformAction(e,kAXPressAction as CFString).rawValue) }
 if action == "focus" { print(AXUIElementSetAttributeValue(e,kAXFocusedAttribute as CFString,kCFBooleanTrue).rawValue) }
 if action == "set" { print(AXUIElementSetAttributeValue(e,kAXValueAttribute as CFString,CommandLine.arguments[4] as CFString).rawValue) }
}
