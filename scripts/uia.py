import sys,time
import comtypes.client as client
u = client.GetModule("UIAutomationCore.dll")
api = client.CreateObject(u.CUIAutomation,interface=u.IUIAutomation)
root=api.ElementFromHandle(int(sys.argv[1]))
walk=api.ControlViewWalker
def children(node,n=12):
    item=walk.GetFirstChildElement(node)
    for _ in range(n):
        if not item: break
        yield item
        item=walk.GetNextSiblingElement(item)
if len(sys.argv)>2:
    field=root.FindFirst(4,api.CreateAndCondition(api.CreatePropertyCondition(u.UIA_AutomationIdPropertyId,"1001"),api.CreatePropertyCondition(u.UIA_ControlTypePropertyId,u.UIA_EditControlTypeId)))
    field.GetCurrentPattern(u.UIA_ValuePatternId).QueryInterface(u.IUIAutomationValuePattern).SetValue(sys.argv[2])
    save=root.FindFirst(4,api.CreateAndCondition(api.CreatePropertyCondition(u.UIA_AutomationIdPropertyId,"1"),api.CreatePropertyCondition(u.UIA_ControlTypePropertyId,u.UIA_ButtonControlTypeId)))
    print(save.CurrentName)
    save.GetCurrentPattern(u.UIA_InvokePatternId).QueryInterface(u.IUIAutomationInvokePattern).Invoke()
    sys.exit()
list(children(root))
time.sleep(.4)
for item in children(root,36):
    print(item.CurrentLocalizedControlType,(item.CurrentName or '')[:30],item.CurrentIsKeyboardFocusable)
    if item.CurrentName == "Event Viewer":
        print([(child.CurrentLocalizedControlType, child.CurrentIsKeyboardFocusable) for child in children(item,24)])
    if item.CurrentLocalizedControlType in ('list','table','data grid'):
        print([i.CurrentLocalizedControlType for i in children(item,3)])
