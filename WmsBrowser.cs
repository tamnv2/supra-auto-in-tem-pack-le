using System.Text.Json;
using System.Text.Json.Serialization;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

namespace SupraAutoPackLe;

internal sealed class BrowserPeek
{
    public bool ok {get;set;}
    public string reason {get;set;}="";
    public bool ready {get;set;}
    public int toteCount {get;set;}
    public int packCount {get;set;}
    public int qtyCount {get;set;}
    public int printCount {get;set;}
    public int finishCount {get;set;}
    public int updateCount {get;set;}
    public int yesCount {get;set;}
    public int noCount {get;set;}
    public bool outboundSlipPrompt {get;set;}
    public int printLabelCount {get;set;}
    public int dialogCount {get;set;}
    public string so {get;set;}="";
    [JsonPropertyName("do")] public string Do {get;set;}="";
}
internal sealed class BrowserSetupPeek
{
    public bool ok {get;set;}
    public string reason {get;set;}="";
    public bool boothDialog {get;set;}
    public bool boothInputReady {get;set;}
    public bool boothValueCorrect {get;set;}
    public bool boothConfirmEnabled {get;set;}
    public bool boothHeaderKnown {get;set;}
    public bool boothCorrect {get;set;}
    public bool printerDialog {get;set;}
    public bool packingReady {get;set;}
    public int accountTriggerCount {get;set;}
    public bool settingsVisible {get;set;}
    public bool printerCorrect {get;set;}
    public bool printerWrong {get;set;}
    public bool printerEmpty {get;set;}
    public bool printerOptionVisible {get;set;}
}
internal sealed class PrinterPointerTarget
{
    public bool ok {get;set;}
    public string reason {get;set;}="";
    public double x {get;set;}
    public double y {get;set;}
}
internal sealed class PrinterSetupPeek
{
    public bool ok {get;set;}
    public string reason {get;set;}="";
    public bool printerDialog {get;set;}
    public bool fieldReady {get;set;}
    public int blockingDialogCount {get;set;}
    public string currentPrinter {get;set;}="";
    public int accountTriggerCount {get;set;}
    public bool settingsVisible {get;set;}
    public bool optionsExpanded {get;set;}
    public bool choiceVisible {get;set;}
    public List<string> options {get;set;}=[];
    public int optionCount {get;set;}
    public bool scanDone {get;set;}
    public bool confirmEnabled {get;set;}
    public bool closeEnabled {get;set;}
}
internal sealed class BrowserResult
{
    public bool ok {get;set;}
    public string reason {get;set;}="";
}

internal sealed class TemChanPeek
{
    public bool ok {get;set;}
    public string reason {get;set;}="";
    public bool statusKnown {get;set;}
    public bool statusValid {get;set;}
    public bool gatherEligible {get;set;}
    public string statusSource {get;set;}="";
    public bool tabReady {get;set;}
    public bool tabSelected {get;set;}
    public int printCount {get;set;}
    public bool dialogOpen {get;set;}
    public bool rangeValid {get;set;}
    public string dialogReason {get;set;}="";
    public int total {get;set;}
    public int begin {get;set;}
    public int finish {get;set;}
    public bool skuKnown {get;set;}
    public int skuCount {get;set;}
    public int unitCount {get;set;}
    public bool fullRange {get;set;}
    public string finishRaw {get;set;}="";
    public string totalRaw {get;set;}="";
}

internal sealed class SkuWatchMatch
{
    public string sku {get;set;}="";
    public string productName {get;set;}="";
    public string pcb {get;set;}="";
    public string orderedQuantity {get;set;}="";
    public string baseUnit {get;set;}="";
}
internal sealed class SkuPagePeek
{
    public bool ok {get;set;}
    public string reason {get;set;}="";
    public int rows {get;set;}
    public int start {get;set;}
    public int end {get;set;}
    public int total {get;set;}
    public int pageSize {get;set;}
    public bool last {get;set;}
    public List<SkuWatchMatch> matches {get;set;}=[];
}
internal sealed class SkuAuditResult
{
    public string state {get;set;}="ERROR";
    public string reason {get;set;}="";
    public int totalRows {get;set;}
    public List<SkuWatchMatch> matches {get;set;}=[];
}
internal sealed class HandoverPeek
{
    public bool ok {get;set;}
    public string reason {get;set;}="";
    public int searchInputCount {get;set;}
    public int searchButtonCount {get;set;}
    public bool searchValueMatches {get;set;}
    public int rowCount {get;set;}
    public int rowActionCount {get;set;}
    public int updateDialogCount {get;set;}
    public int quantityInputCount {get;set;}
    public int updateButtonCount {get;set;}
    public bool quantityMatches {get;set;}
    public int confirmDialogCount {get;set;}
    public int confirmYesCount {get;set;}
}

internal sealed class WmsBrowser : UserControl
{
    private const string Target="https://wms-supra.winmart.vn/sft3/app/saleorder/packing";
    private const string TemChanList="https://wms-supra.winmart.vn/sft3/app/saleorder/list";
    private bool _temChanMode;
    private bool _temChanRouting;
    private int _temChanRedirects;
    private DateTime _lastTemChanRouteAt=DateTime.MinValue;
    // A pre-login visit to /saleorder/list is not proof of authentication:
    // SSO can send the user to the WMS landing page afterwards. Keep routing
    // active until the real signed-in account control is visible on the list.
    public async Task TryNavigateTemChanListAfterLoginAsync()
    {
        if(!_temChanMode || !_temChanRouting || !Ready)return;
        var core=_view.CoreWebView2;
        if(core is null || !Uri.TryCreate(core.Source,UriKind.Absolute,out var uri))return;
        if(uri.Scheme!="https" || uri.Host!="wms-supra.winmart.vn" ||
           !uri.AbsolutePath.StartsWith("/sft3/app/",StringComparison.OrdinalIgnoreCase))
            return;
        if(uri.AbsolutePath.TrimEnd('/').Equals("/sft3/app/saleorder/list",
            StringComparison.OrdinalIgnoreCase))
        {
            var p=await PrinterPeekAsync();
            if(_temChanMode && p?.ok==true && p.accountTriggerCount==1)
            {
                _temChanRouting=false;
                _storage.Trace("SETUP","SO_LIST_AUTHENTICATED","DONE");
            }
            return;
        }
        if(_temChanRedirects>=3 ||
           DateTime.UtcNow-_lastTemChanRouteAt<TimeSpan.FromSeconds(3))return;
        // The route must be an authenticated WMS application page, not a
        // password form / SSO callback. Query only a button count, no secrets.
        string authenticated;
        try
        {
            authenticated=await core.ExecuteScriptAsync(
                "!!document.querySelector('mat-toolbar#app-header app-header > button.mat-menu-trigger.m-r-5')");
        }
        catch{return;}
        if(authenticated!="true" || !_temChanMode || !_temChanRouting ||
           _temChanRedirects>=3 ||
           DateTime.UtcNow-_lastTemChanRouteAt<TimeSpan.FromSeconds(3) ||
           !string.Equals(core.Source,uri.AbsoluteUri,StringComparison.OrdinalIgnoreCase))return;
        _temChanRedirects++;
        _lastTemChanRouteAt=DateTime.UtcNow;
        _storage.Trace("SETUP","RETURN_SO_LIST_ROUTE","DONE");
        core.Navigate(TemChanList);
    }
    public async Task<PrinterSetupPeek?> PrinterPeekAsync(string selected="")
    {
        if(!Ready || _view.CoreWebView2 is null)return null;
        try
        {
            var core=_view.CoreWebView2;
            await core.ExecuteScriptAsync(WmsPrinterSetupJs.Script);
            var raw=await core.ExecuteScriptAsync(
                "window.__supraPrinterV1?.peek("+JsonSerializer.Serialize(selected)+
                ") || {ok:false,reason:'NO_PRINTER_SCRIPT'}");
            return JsonSerializer.Deserialize<PrinterSetupPeek>(raw);
        }
        catch(Exception ex)
        {
            _storage.TraceException("PRINTER","PEEK_EXCEPTION",ex);
            _storage.Trace("PRINTER","PEEK_FAILED","ERROR");
            return null;
        }
    }
    // DevTools Input.dispatchMouseEvent sends a real Chromium pointer event
    // to an element verified by unique DOM semantics and fresh hit testing.
    // CSS viewport coordinates are derived only at click time, never guessed,
    // persisted or used to locate a business object.
    private async Task<BrowserResult> PrinterNativeExpandAsync()
    {
        var core=_view.CoreWebView2;
        if(core is null)return new(){reason="WEB_NOT_READY"};
        // A real employee click may already have opened Angular's options.
        // Do not clear the query or close a working menu by clicking again.
        var already=await PrinterPeekAsync();
        if(already?.printerDialog==true && already.optionsExpanded && already.optionCount>0)
        {
            _storage.Trace("PRINTER","OPTIONS_ALREADY_VISIBLE","DONE",0,
                "COUNT="+already.optionCount);
            return new(){ok=true,reason="OPTIONS_ALREADY_VISIBLE"};
        }
        _storage.Trace("PRINTER","NATIVE_EXPAND_START","WAIT");
        var json=await core.ExecuteScriptAsync(
            "window.__supraPrinterV1?.pointerTarget('EXPAND') || "+ 
            "{ok:false,reason:'NO_PRINTER_SCRIPT'}");
        var target=JsonSerializer.Deserialize<PrinterPointerTarget>(json);
        if(target?.ok!=true)
        {
            var reason=target?.reason??"PRINTER_TARGET_NOT_READY";
            _storage.Trace("PRINTER","NATIVE_TARGET_INVALID","BLOCKED",0,reason);
            if(reason=="NATIVE_SELECT")
                return await PrinterScriptActionAsync("EXPAND","");
            return new(){reason=reason};
        }
        var xy=new {x=target.x,y=target.y};
        await core.CallDevToolsProtocolMethodAsync("Input.dispatchMouseEvent",
            JsonSerializer.Serialize(new {type="mouseMoved",xy.x,xy.y,button="none"}));
        await core.CallDevToolsProtocolMethodAsync("Input.dispatchMouseEvent",
            JsonSerializer.Serialize(new {type="mousePressed",xy.x,xy.y,button="left",clickCount=1}));
        await core.CallDevToolsProtocolMethodAsync("Input.dispatchMouseEvent",
            JsonSerializer.Serialize(new {type="mouseReleased",xy.x,xy.y,button="left",clickCount=1}));
        // Allow Angular's asynchronous overlay and option stream to hydrate.
        for(var attempt=0;attempt<5;attempt++)
        {
            await Task.Delay(250);
            var peek=await PrinterPeekAsync();
            if(peek?.optionsExpanded==true && peek.optionCount>0)
            {
                _storage.Trace("PRINTER","NATIVE_OPTIONS_VISIBLE","DONE",0,
                    "COUNT="+peek.optionCount);
                return new(){ok=true,reason="NATIVE_POINTER_OPTIONS_VISIBLE"};
            }
        }
        // Only if a trusted browser click failed: clear the SEARCH query,
        // never confirm or change the stored printer without real options.
        _storage.Trace("PRINTER","NATIVE_OPTIONS_EMPTY","WAIT");
        var fallback=await PrinterScriptActionAsync("EXPAND","");
        if(!fallback.ok)
        {
            _storage.Trace("PRINTER","FALLBACK_EXPAND_BLOCKED","BLOCKED",0,
                fallback.reason??"UNSPECIFIED");
            return fallback;
        }
        for(var attempt=0;attempt<5;attempt++)
        {
            await Task.Delay(250);
            var peek=await PrinterPeekAsync();
            if(peek?.optionsExpanded==true && peek.optionCount>0)
            {
                _storage.Trace("PRINTER","FALLBACK_OPTIONS_VISIBLE","DONE",0,
                    "COUNT="+peek.optionCount);
                return new(){ok=true,reason="SEARCH_QUERY_OPTIONS_VISIBLE"};
            }
        }
        _storage.Trace("PRINTER","OPTIONS_NOT_OPEN","ERROR");
        return new(){reason="PRINTER_DROPDOWN_DID_NOT_OPEN"};
    }
    private async Task<BrowserResult> PrinterScriptActionAsync(string action,string selection)
    {
        var core=_view.CoreWebView2;
        if(core is null)return new(){reason="WEB_NOT_READY"};
        var raw=await core.ExecuteScriptAsync(
            "window.__supraPrinterV1?.perform("+
            JsonSerializer.Serialize(action)+","+
            JsonSerializer.Serialize(selection)+") || {ok:false,reason:'NO_PRINTER_SCRIPT'}");
        return JsonSerializer.Deserialize<BrowserResult>(raw) ??
            new(){reason="PRINTER_SCRIPT_INVALID"};
    }
    public async Task<BrowserResult> PrinterActionAsync(string action,string selection="")
    {
        if(!Ready || _view.CoreWebView2 is null)return new(){reason="WEB_NOT_READY"};
        try
        {
            var core=_view.CoreWebView2;
            await core.ExecuteScriptAsync(WmsPrinterSetupJs.Script);
            if(action=="EXPAND")return await PrinterNativeExpandAsync();
            var result=await PrinterScriptActionAsync(action,selection);
            // Never trace the selected printer or other business/UI values.
            var safeReason=System.Text.RegularExpressions.Regex.IsMatch(
                result.reason??"","^[A-Z0-9_]{1,60}$")?result.reason:"UNSPECIFIED";
            if(action is "ACCOUNT_OPEN" or "PRINTER_MENU" or "PICK" or
                "CONFIRM" or "CLOSE" or "SCAN_RESET")
                _storage.Trace("PRINTER","ACTION_"+action,
                    result.ok?"DONE":"BLOCKED",0,
                    result.ok?"":safeReason);
            return result;
        }
        catch(Exception ex)
        {
            _storage.TraceException("PRINTER","ACTION_EXCEPTION",ex);
            _storage.Trace("PRINTER","ACTION_FAILED","ERROR");
            return new(){reason="PRINTER_SCRIPT_CALL_FAILED"};
        }
    }
    public void SetOperationMode(bool temChan)
    {
        _temChanMode=temChan;
        _temChanRouting=temChan;
        _temChanRedirects=0;
        _lastTemChanRouteAt=DateTime.MinValue;
        _startupRouting=!temChan;
        _startupRedirects=0;
        _printPage.Text=temChan?"WMS · KIỆN HÀNG":"WMS · ĐÓNG GÓI";
        // Keep the existing loose-packing browser area effectively unchanged.
        _webPages.Appearance=temChan?TabAppearance.Normal:TabAppearance.FlatButtons;
        _webPages.SizeMode=temChan?TabSizeMode.Normal:TabSizeMode.Fixed;
        _webPages.ItemSize=temChan?new Size(135,28):new Size(1,1);
        if(temChan)
        {
            if(!_webPages.TabPages.Contains(_correctionPage))
                _webPages.TabPages.Add(_correctionPage);
            if(!_webPages.TabPages.Contains(_skuPage))
                _webPages.TabPages.Add(_skuPage);
        }
        else
        {
            _webPages.SelectedTab=_printPage;
            _webPages.TabPages.Remove(_correctionPage);
            _webPages.TabPages.Remove(_skuPage);
        }
        if(Ready && _view.CoreWebView2 is not null)
            _view.CoreWebView2.Navigate(temChan ? TemChanList : Target);
    }
    public void FocusPrintTab()
    {
        if(IsDisposed)return;
        _webPages.SelectedTab=_printPage;
    }

    /// <summary>Opens the manual WMS handover page in a second WebView2 using
    /// the existing environment and profile. Does not read, store or export cookies.</summary>
    public async Task<bool> OpenCorrectionAsync()
    {
        if(!Ready || !_temChanMode || _sharedEnvironment is null || IsDisposed)
            return false;
        try
        {
            if(!_webPages.TabPages.Contains(_correctionPage))
                _webPages.TabPages.Add(_correctionPage);
            // A selected tab guarantees the embedded browser has a parent HWND.
            _webPages.SelectedTab=_correctionPage;
            if(!_correctionReady)
            {
                // Secondary browser must initialize even if outer WMS tab is hidden.
                // Force a native HWND without activating or revealing the top-level tab.
                _ = _correctionView.Handle;
                var options=_sharedEnvironment.CreateCoreWebView2ControllerOptions();
                options.IsInPrivateModeEnabled=false;
                await _correctionView.EnsureCoreWebView2Async(_sharedEnvironment,options);
                var core=_correctionView.CoreWebView2;
                core.Settings.AreDevToolsEnabled=false;
                core.Settings.IsWebMessageEnabled=true;
                core.Settings.AreDefaultContextMenusEnabled=false;
                await core.AddScriptToExecuteOnDocumentCreatedAsync(WmsRecorderJs.Script);
                core.WebMessageReceived+=(_,e)=>{
                    if(!_recorder.Active)return;
                    try{_recorder.Accept(e.TryGetWebMessageAsString(),e.Source);}
                    catch{_storage.Trace("RECORDER","CORRECTION_INVALID_MESSAGE","ERROR");}
                };
                core.Settings.IsPasswordAutosaveEnabled=true;
                core.NavigationStarting+=(_,e)=>{
                    if(!AllowedUrl(e.Uri))
                    {
                        e.Cancel=true;
                        _storage.Trace("WEB","CORRECTION_URL_BLOCKED","BLOCKED");
                    }
                };
                core.NavigationCompleted+=async (_,e)=>{
                    _storage.Trace("EVEN",e.IsSuccess?"CORRECTION_PAGE_LOADED":"CORRECTION_PAGE_FAILED",
                        e.IsSuccess?"DONE":"ERROR");
                    if(_recorder.Active)
                    {
                        _recorder.Navigation(core.Source,e.IsSuccess?"LOADED":"ERROR");
                        if(e.IsSuccess && WmsActionRecorder.AllowedSource(core.Source))
                        {
                            try
                            {
                                await core.ExecuteScriptAsync(WmsRecorderJs.Script);
                                await core.ExecuteScriptAsync("window.__supraActionsV17?.setActive(true)");
                            }
                            catch{_storage.Trace("RECORDER","CORRECTION_REATTACH_FAILED","ERROR");}
                        }
                    }
                    if(!e.IsSuccess)return;
                    if(Uri.TryCreate(core.Source,UriKind.Absolute,out var uri) &&
                       (uri.Host.Equals("auth-supra.winmart.vn",StringComparison.OrdinalIgnoreCase) ||
                        uri.AbsolutePath.Contains("/login",StringComparison.OrdinalIgnoreCase)))
                        LoginRequired?.Invoke();
                };
                core.NewWindowRequested+=(_,e)=>{
                    e.Handled=true;
                    _storage.Trace("WEB","CORRECTION_POPUP_BLOCKED","BLOCKED");
                };
                core.ProcessFailed+=(_,_)=>_storage.Trace("WEB","CORRECTION_PROCESS_FAILED","ERROR");
                _correctionReady=true;
            }
            if(!_webPages.TabPages.Contains(_correctionPage))
                _webPages.TabPages.Add(_correctionPage);
            _webPages.SelectedTab=_correctionPage;
            _correctionView.CoreWebView2.Navigate(CorrectionUrl);
            _storage.Trace("EVEN","MANUAL_CORRECTION_OPENED","DONE");
            return true;
        }
        catch(Exception ex)
        {
            _storage.TraceException("EVEN","CORRECTION_BROWSER_FAILED",ex);
            return false;
        }
    }

    private async Task<CoreWebView2> EnsureSkuViewAsync()
    {
        if(_skuReady && _skuView.CoreWebView2 is not null)
            return _skuView.CoreWebView2;
        if(!_temChanMode || !Ready || _sharedEnvironment is null)
            throw new InvalidOperationException("SKU_BROWSER_NOT_READY");
        if(!_webPages.TabPages.Contains(_skuPage))_webPages.TabPages.Add(_skuPage);
        var previous=_webPages.SelectedTab;
        try
        {
            // On the first SO only, create the native browser handle. Afterwards
            // all SKU reads are hidden and independent of the printing WMS view.
            _webPages.SelectedTab=_skuPage;
            _ = _skuView.Handle;
            var options=_sharedEnvironment.CreateCoreWebView2ControllerOptions();
            options.IsInPrivateModeEnabled=false;
            await _skuView.EnsureCoreWebView2Async(_sharedEnvironment,options);
            var core=_skuView.CoreWebView2;
            core.Settings.AreDevToolsEnabled=false;
            core.Settings.AreDefaultContextMenusEnabled=false;
            core.Settings.IsPasswordAutosaveEnabled=true;
            core.Settings.IsGeneralAutofillEnabled=false;
            core.Settings.IsWebMessageEnabled=false;
            await core.AddScriptToExecuteOnDocumentCreatedAsync(WmsSkuJs.Script);
            core.NavigationStarting+=(_,e)=>{
                if(!AllowedUrl(e.Uri))
                {
                    e.Cancel=true;
                    _storage.Trace("SKU","NAVIGATION_BLOCKED","BLOCKED");
                }
            };
            core.ProcessFailed+=(_,_)=>{
                _skuReady=false;
                _storage.Trace("SKU","PROCESS_FAILED","ERROR");
            };
            core.NewWindowRequested+=(_,e)=>{e.Handled=true;};
            _skuReady=true;
            _storage.Trace("SKU","READER_READY","DONE");
            return core;
        }
        finally
        {
            if(!IsDisposed && previous is not null && _webPages.TabPages.Contains(previous))
                _webPages.SelectedTab=previous;
            else if(!IsDisposed)_webPages.SelectedTab=_printPage;
        }
    }

    /// <summary>Read-only WMS DOM scan; runs concurrently with the print-tab
    /// workflow, never accessing cookies, APIs or web requests.</summary>
    public async Task<SkuAuditResult> ScanSkuAsync(
        string so,IReadOnlyCollection<string> watched,CancellationToken ct)
    {
        var result=new SkuAuditResult();
        if(!_temChanMode || !Ready ||
           !System.Text.RegularExpressions.Regex.IsMatch(so,@"^[A-Z0-9_-]{5,50}$"))
        {
            result.reason="SKU_BROWSER_NOT_READY";return result;
        }
        try
        {
            ct.ThrowIfCancellationRequested();
            var core=await EnsureSkuViewAsync();
            core.Navigate("https://wms-supra.winmart.vn/sft3/app/saleorder/details/"+
                Uri.EscapeDataString(so)+"?PickType=PickOrder");
            var query=JsonSerializer.Serialize(watched.ToArray());
            var serializedSo=JsonSerializer.Serialize(so);
            var watch=System.Diagnostics.Stopwatch.StartNew();
            var seenEnd=0;
            var expectedTotal=0;
            var pages=0;
            var matches=new List<SkuWatchMatch>();
            string lastReason="LOADING";
            while(watch.Elapsed<TimeSpan.FromSeconds(18) && pages<80)
            {
                ct.ThrowIfCancellationRequested();
                if(!_skuReady || core!=_skuView.CoreWebView2)
                    throw new InvalidOperationException("SKU_READER_RESTARTED");
                string raw=await core.ExecuteScriptAsync(
                    "window.__supraSkuAuditV1?.peek("+serializedSo+","+query+
                    ") || {ok:false,reason:'SCRIPT_MISSING'}");
                var peek=JsonSerializer.Deserialize<SkuPagePeek>(raw);
                if(peek?.ok!=true)
                {
                    lastReason=peek?.reason??"SKU_PEEK_INVALID";
                    if(lastReason=="SCRIPT_MISSING")
                        await core.ExecuteScriptAsync(WmsSkuJs.Script);
                    else if(lastReason=="MAIN_TAB_NOT_SELECTED")
                        await core.ExecuteScriptAsync(
                            "window.__supraSkuAuditV1?.activate("+serializedSo+")");
                    else if(lastReason=="SKU_COLUMNS_CHANGED" || lastReason=="PAGINATION_INVALID" ||
                            lastReason=="SKU_ROW_INCOMPLETE" || lastReason=="SKU_CELL_EMPTY" ||
                            lastReason=="WRONG_SO_PAGE")
                    {
                        if(lastReason!="WRONG_SO_PAGE" || watch.ElapsedMilliseconds>6000)
                            break;
                    }
                    await Task.Delay(140,ct);
                    continue;
                }
                if(peek.pageSize!=100)
                {
                    lastReason="SELECTING_PAGE_100";
                    await core.ExecuteScriptAsync(
                        "window.__supraSkuAuditV1?.page100("+serializedSo+")");
                    await Task.Delay(140,ct);
                    continue;
                }
                // Never convert a not-yet-loaded or malformed page to "no match".
                if(peek.total<1 || peek.start<1 || peek.end<peek.start)
                {
                    lastReason="EMPTY_OR_INCOMPLETE_TABLE";
                    await Task.Delay(140,ct);
                    continue;
                }
                if(peek.start<=seenEnd)
                {
                    lastReason="PAGINATION_STALE";
                    await Task.Delay(140,ct);
                    continue;
                }
                if(peek.start!=seenEnd+1 || peek.rows!=peek.end-peek.start+1)
                {
                    lastReason="PAGE_ROWS_MISMATCH";
                    break;
                }
                if(expectedTotal!=0 && peek.total!=expectedTotal)
                {
                    lastReason="PAGE_TOTAL_CHANGED";
                    break;
                }
                expectedTotal=peek.total;
                seenEnd=peek.end;
                pages++;
                matches.AddRange(peek.matches);
                if(peek.last && seenEnd==peek.total)
                {
                    result.state="OK";
                    result.reason="COMPLETE";
                    result.totalRows=seenEnd;
                    result.matches=matches;
                    _storage.Trace("SKU","SO_SCAN","DONE",watch.ElapsedMilliseconds,
                        "ROWS="+seenEnd+";MATCHES="+matches.Count+";PAGES="+pages);
                    return result;
                }
                lastReason="NEXT_PAGE";
                var moved=await core.ExecuteScriptAsync(
                    "window.__supraSkuAuditV1?.next("+serializedSo+")");
                var action=JsonSerializer.Deserialize<BrowserResult>(moved);
                if(action?.ok!=true)
                {
                    lastReason=action?.reason??"NEXT_FAILED";
                    break;
                }
                await Task.Delay(140,ct);
            }
            result.reason=lastReason=="LOADING"?"SKU_TIMEOUT":lastReason;
            result.matches=[]; // Partial pages cannot be presented as complete.
            _storage.Trace("SKU","SO_SCAN","ERROR",watch.ElapsedMilliseconds);
            return result;
        }
        catch(OperationCanceledException)
        {
            result.reason="CANCELLED";
            return result;
        }
        catch(Exception ex)
        {
            _storage.TraceException("SKU","SO_SCAN_EXCEPTION",ex);
            result.reason="SKU_READER_FAILED";
            return result;
        }
    }

    public async Task<HandoverPeek?> HandoverPeekAsync(string so,int quantity)
    {
        if(!_temChanMode || !_correctionReady || _correctionView.CoreWebView2 is null)
            return null;
        try
        {
            var core=_correctionView.CoreWebView2;
            await core.ExecuteScriptAsync(WmsHandoverJs.Script);
            var result=await core.ExecuteScriptAsync(
                "window.__supraHandoverV1?.peek("+JsonSerializer.Serialize(so)+","+
                quantity+") || {ok:false,reason:'SCRIPT_MISSING'}");
            return JsonSerializer.Deserialize<HandoverPeek>(result);
        }
        catch(Exception ex)
        {
            _storage.TraceException("EVEN","HANDOVER_PEEK_EXCEPTION",ex);
            return null;
        }
    }

    public async Task<BrowserResult> HandoverActionAsync(string action,string so,int quantity)
    {
        if(!_temChanMode || !_correctionReady || _correctionView.CoreWebView2 is null)
            return new(){reason="CORRECTION_BROWSER_NOT_READY"};
        try
        {
            var core=_correctionView.CoreWebView2;
            await core.ExecuteScriptAsync(WmsHandoverJs.Script);
            var raw=await core.ExecuteScriptAsync(
                "window.__supraHandoverV1?.perform("+
                JsonSerializer.Serialize(action)+","+JsonSerializer.Serialize(so)+","+
                quantity+") || {ok:false,reason:'SCRIPT_MISSING'}");
            var parsed=JsonSerializer.Deserialize<BrowserResult>(raw) ??
                new(){reason="INVALID_RESPONSE"};
            _storage.Trace("EVEN","HANDOVER_"+action,parsed.ok?"DONE":"BLOCKED");
            return parsed;
        }
        catch(Exception ex)
        {
            _storage.TraceException("EVEN","HANDOVER_ACTION_EXCEPTION",ex);
            return new(){reason="HANDOVER_DISPATCH_UNCERTAIN"};
        }
    }

    public bool NavigateTemChan(string so)
    {
        if(!_temChanMode||!Ready||_view.CoreWebView2 is null ||
           !System.Text.RegularExpressions.Regex.IsMatch(so,@"^[A-Z0-9_-]{5,50}$"))return false;
        _view.CoreWebView2.Navigate(
            "https://wms-supra.winmart.vn/sft3/app/saleorder/details/"+
            Uri.EscapeDataString(so)+"?PickType=PickOrder");
        return true;
    }
    public async Task<bool> ReloadTemChanAsync(string so,CancellationToken ct)
    {
        if(!_temChanMode||!Ready||_view.CoreWebView2 is not { } core)return false;
        var expected="https://wms-supra.winmart.vn/sft3/app/saleorder/details/"+Uri.EscapeDataString(so)+"?PickType=PickOrder";
        if(!string.Equals(core.Source,expected,StringComparison.OrdinalIgnoreCase))return false;
        var done=new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        EventHandler<CoreWebView2NavigationCompletedEventArgs> handler=(_,e)=>done.TrySetResult(e.IsSuccess&&string.Equals(core.Source,expected,StringComparison.OrdinalIgnoreCase));
        core.NavigationCompleted+=handler;
        try{core.Reload();return await done.Task.WaitAsync(TimeSpan.FromSeconds(30),ct);}
        finally{core.NavigationCompleted-=handler;}
    }
    public async Task<TemChanPeek?> TemChanPeekAsync(string so)
    {
        if(!_temChanMode||!Ready||_view.CoreWebView2 is null)return null;
        try
        {
            var core=_view.CoreWebView2;
            await core.ExecuteScriptAsync(WmsTemChanJs.Script);
            var result=await core.ExecuteScriptAsync(
                "window.__supraTemChanV1?.peek("+JsonSerializer.Serialize(so)+
                ") || {ok:false,reason:'SCRIPT_MISSING'}");
            return JsonSerializer.Deserialize<TemChanPeek>(result);
        }
        catch(Exception ex)
        {
            _storage.TraceException("EVEN","PEEK_EXCEPTION",ex);
            return null;
        }
    }
    public async Task<BrowserResult> TemChanPerformAsync(string action,string so)
    {
        if(!_temChanMode||!Ready||_view.CoreWebView2 is null)
            return new(){reason="WMS_NOT_READY"};
        try
        {
            var core=_view.CoreWebView2;
            await core.ExecuteScriptAsync(WmsTemChanJs.Script);
            var result=await core.ExecuteScriptAsync(
                "window.__supraTemChanV1?.perform("+JsonSerializer.Serialize(action)+","+
                JsonSerializer.Serialize(so)+") || {ok:false,reason:'SCRIPT_MISSING'}");
            var parsed=JsonSerializer.Deserialize<BrowserResult>(result)??new(){reason="INVALID_RESULT"};
            _storage.Trace("EVEN","WMS_ACTION_"+action,parsed.ok?"DONE":"BLOCKED");
            return parsed;
        }
        catch(Exception ex)
        {
            _storage.TraceException("EVEN","ACTION_EXCEPTION",ex);
            return new(){reason="ACTION_DISPATCH_UNCERTAIN"};
        }
    }
    private readonly WebView2 _view=new(){Dock=DockStyle.Fill};
    private readonly TabControl _webPages=new(){Dock=DockStyle.Fill};
    private readonly TabPage _printPage=new("WMS · IN TEM");
    private readonly TabPage _correctionPage=new("WMS · SỬA KIỆN");
    private readonly WebView2 _correctionView=new(){Dock=DockStyle.Fill};
    private readonly TabPage _skuPage=new("WMS · THÔNG TIN CHÍNH");
    private readonly WebView2 _skuView=new(){Dock=DockStyle.Fill};
    private bool _skuReady;
    private CoreWebView2Environment? _sharedEnvironment;
    private bool _correctionReady;
    public event Action? CorrectionFinished;
    private const string CorrectionUrl="https://wms-supra.winmart.vn/sft3/app/manager/sohandover";
    private readonly LocalStore _storage;
    private readonly string _profile;
    private readonly Action _openBrowserTab;
    private readonly WmsActionRecorder _recorder;
    public bool Recording=>_recorder.Active;
    private bool _startupRouting=true;
    private int _startupRedirects;
    private bool _clearingProfile;
    public event Action? LoginRequired;
    public bool Ready {get;private set;}
    public WmsBrowser(LocalStore storage,Action openBrowserTab)
    {
        _storage=storage;
        _openBrowserTab=openBrowserTab;
        _profile=Path.Combine(storage.Root,"webview2-profile");
        _recorder=new WmsActionRecorder(storage.Root);
        Dock=DockStyle.Fill;
        _printPage.Controls.Add(_view);
        var correctionShell=new TableLayoutPanel {Dock=DockStyle.Fill,RowCount=2,ColumnCount=1};
        correctionShell.RowStyles.Add(new RowStyle(SizeType.Absolute,54));
        correctionShell.RowStyles.Add(new RowStyle(SizeType.Percent,100));
        var correctionDone=new Button {Text="ĐÃ SỬA XONG · KIỂM TRA LẠI SO",
            Dock=DockStyle.Fill,BackColor=Color.FromArgb(23,132,75),ForeColor=Color.White,
            Font=new Font("Segoe UI",11,FontStyle.Bold)};
        correctionDone.Click+=(_,_)=>CorrectionFinished?.Invoke();
        correctionShell.Controls.Add(correctionDone,0,0);
        correctionShell.Controls.Add(_correctionView,0,1);
        _correctionPage.Controls.Add(correctionShell);
        _skuPage.Controls.Add(_skuView);
        _webPages.TabPages.Add(_printPage);
        Controls.Add(_webPages);
    }
    public void Reveal()
    {
        if(!IsDisposed)_openBrowserTab();
    }
    public void Terminate()
    {
        Ready=false;
        _startupRouting=false;
        // A persistent browser profile retains site sessions and passwords by user choice.
        // This application never reads, logs or exports the profile contents.
        _correctionView.Dispose();
        _skuView.Dispose();
        _view.Dispose();
    }
    public async Task InitializeAsync()
    {
        if(Ready)return;
        try
        {
            Directory.CreateDirectory(_profile);
            var env=await CoreWebView2Environment.CreateAsync(null,_profile);
            _sharedEnvironment=env;
            var settings=env.CreateCoreWebView2ControllerOptions();
            settings.IsInPrivateModeEnabled=false;
            await _view.EnsureCoreWebView2Async(env,settings);
            var core=_view.CoreWebView2;
            // The separate, user-started recorder listens to filtered DOM events.
            // No HTTP payloads, cookie reads or DevTools network capture.
            core.Settings.IsWebMessageEnabled=true;
            core.Settings.AreDevToolsEnabled=false;
            core.Settings.AreDefaultContextMenusEnabled=false;
            core.Settings.IsPasswordAutosaveEnabled=true;
            // Password manager is separate from saving names, addresses and other form data.
            core.Settings.IsGeneralAutofillEnabled=false;
            await core.AddScriptToExecuteOnDocumentCreatedAsync(WmsWorkflowJs.Script);
            await core.AddScriptToExecuteOnDocumentCreatedAsync(WmsRecorderJs.Script);
            await core.AddScriptToExecuteOnDocumentCreatedAsync(WmsTemChanJs.Script);
            await core.AddScriptToExecuteOnDocumentCreatedAsync(WmsPrinterSetupJs.Script);
            core.WebMessageReceived+=(_,e)=>
            {
                if(!_recorder.Active)return;
                try{_recorder.Accept(e.TryGetWebMessageAsString(),e.Source);}
                catch{_storage.Trace("RECORDER","INVALID_MESSAGE","ERROR");}
            };
            core.NavigationStarting+=(_,e)=>{
                if(!AllowedUrl(e.Uri))
                {
                    e.Cancel=true;
                    _storage.Trace("WEB","URL_BLOCKED","BLOCKED");
                }
            };
            core.NavigationCompleted+=async (_,e)=>
            {
                _storage.Trace("WEB",e.IsSuccess?"NAVIGATION_DONE":"NAVIGATION_ERROR",
                    e.IsSuccess?"OK":"ERROR");
                if(_recorder.Active)
                {
                    _recorder.Navigation(core.Source,e.IsSuccess?"LOADED":"ERROR");
                    if(e.IsSuccess)
                    {
                        try
                        {
                            await core.ExecuteScriptAsync(WmsRecorderJs.Script);
                            await core.ExecuteScriptAsync(
                                "window.__supraActionsV17?.setActive(true)");
                        }
                        catch{_storage.Trace("RECORDER","NAV_REATTACH_FAILED","ERROR");}
                    }
                }
                if(!e.IsSuccess)return;
                if(!_clearingProfile && Uri.TryCreate(core.Source,UriKind.Absolute,out var destination) &&
                   (destination.Host.Equals("auth-supra.winmart.vn",StringComparison.OrdinalIgnoreCase) ||
                    (destination.Host.Equals("wms-supra.winmart.vn",StringComparison.OrdinalIgnoreCase) &&
                     destination.AbsolutePath.Contains("/login",StringComparison.OrdinalIgnoreCase))))
                    LoginRequired?.Invoke();
                TryNavigatePackingAfterLogin();
                await TryNavigateTemChanListAfterLoginAsync();
            };
            core.ProcessFailed+=(_,_)=>{Ready=false;_storage.Trace("WEB","PROCESS_FAILED","ERROR");};
            core.NewWindowRequested+=(_,e)=>{
                // Do not allow uncontrolled popup navigation to external endpoints.
                e.Handled=true;
                _storage.Trace("WEB","POPUP_BLOCKED","NEEDS_HUMAN");
            };
            // Clear site sessions from both WMS and auth origins in THIS application's
            // WebView2 profile before first network navigation. This intentionally
            // preserves PasswordAutosave, GeneralAutofill, browser history and settings.
            // Fail closed: never open WMS using an existing session if clearing fails.
            await core.Profile.ClearBrowsingDataAsync(CoreWebView2BrowsingDataKinds.AllSite);
            _storage.Trace("WEB","STARTUP_SITE_SESSION_CLEARED","DONE");
            Ready=true;
            core.Navigate(_temChanMode ? TemChanList : Target);
        }
        catch(Exception e)
        {
            _storage.Trace("WEB","INIT_FAILED","ERROR");
            throw new InvalidOperationException("Không khởi tạo WMS hoặc không xóa được phiên cũ. "+
                "Trình duyệt chưa mở để tránh dùng lại phiên đăng nhập. "+e.Message,e);
        }
    }
    public async Task BeginRecordingAsync()
    {
        if(!Ready||_view.CoreWebView2==null)
            throw new InvalidOperationException("Trình duyệt WMS chưa sẵn sàng.");
        // Record the browser tab the operator is actually manipulating.
        var core=_webPages.SelectedTab==_correctionPage && _correctionReady
            ? _correctionView.CoreWebView2 : _view.CoreWebView2;
        if(core is null)
            throw new InvalidOperationException("Tab WMS chưa sẵn sàng.");
        if(!WmsActionRecorder.AllowedSource(core.Source))
            throw new InvalidOperationException("Đăng nhập WMS trước khi bật ghi thao tác.");
        await _recorder.StartAsync(core.Source);
        try
        {
            await core.ExecuteScriptAsync(WmsRecorderJs.Script);
            var result=await core.ExecuteScriptAsync("!!window.__supraActionsV17");
            if(result!="true")throw new InvalidOperationException("DOM recorder chưa được cài vào trang.");
            await core.ExecuteScriptAsync("window.__supraActionsV17.setActive(true)");
            _storage.Trace("RECORDER","START","DONE");
        }
        catch
        {
            // Preserve partial recording, stop and export whenever possible.
            try{await _recorder.StopAndExportAsync();}catch{}
            _storage.Trace("RECORDER","START","ERROR");
            throw;
        }
    }
    public async Task<string> EndRecordingAsync()
    {
        if(!_recorder.Active)
            throw new InvalidOperationException("Chưa bắt đầu ghi thao tác.");
        var cores=new[] { _view.CoreWebView2,
            _correctionReady?_correctionView.CoreWebView2:null };
        foreach(var core in cores)
        {
            if(core is null || !WmsActionRecorder.AllowedSource(core.Source))continue;
            try
            {
                await core.ExecuteScriptAsync("window.__supraActionsV17?.snapshot('Finish recording')");
                await Task.Delay(130);
                await core.ExecuteScriptAsync("window.__supraActionsV17?.setActive(false)");
            }
            catch{_storage.Trace("RECORDER","FINAL_SNAPSHOT_UNAVAILABLE","ERROR");}
        }
        var file=await _recorder.StopAndExportAsync();
        _storage.Trace("RECORDER","EXPORTED","DONE",0,"EVENTS="+_recorder.Count);
        return file;
    }
    private static bool AllowedUrl(string text)
    {
        if(!Uri.TryCreate(text,UriKind.Absolute,out var uri))return false;
        if(uri.Scheme!="https")return false;
        return uri.Host.Equals("wms-supra.winmart.vn",StringComparison.OrdinalIgnoreCase)||
               uri.Host.Equals("auth-supra.winmart.vn",StringComparison.OrdinalIgnoreCase);
    }
    // Only redirect from a loaded, authenticated WMS application route, never from
    // the login host, password form or any non-WMS site. Bounded per startup.
    public void TryNavigatePackingAfterLogin()
    {
        if(_temChanMode||!_startupRouting||_startupRedirects>=3)return;
        var core=_view.CoreWebView2;
        if(core==null || !Uri.TryCreate(core.Source,UriKind.Absolute,out var uri))return;
        if(!uri.Scheme.Equals("https",StringComparison.OrdinalIgnoreCase) ||
           !uri.Host.Equals("wms-supra.winmart.vn",StringComparison.OrdinalIgnoreCase) ||
           !uri.AbsolutePath.StartsWith("/sft3/app/",StringComparison.OrdinalIgnoreCase) ||
           uri.AbsolutePath.TrimEnd('/').Equals("/sft3/app/saleorder/packing",StringComparison.OrdinalIgnoreCase))
            return;
        _startupRedirects++;
        _storage.Trace("SETUP","RETURN_PACKING_ROUTE","OK");
        core.Navigate(Target);
    }
    /// <summary>
    /// Clears browser-managed site data including cookies, cache, stored passwords and
    /// autofill entries from this application's WebView2 profile only. Never touches
    /// operational history, employee records or diagnostic logs.
    /// </summary>
    public async Task ClearBrowsingDataAsync()
    {
        var core=_view.CoreWebView2;
        if(!Ready||core==null||_clearingProfile)
            throw new InvalidOperationException("WMS_BROWSER_NOT_READY");
        _clearingProfile=true;
        StopStartupRouting();
        try
        {
            // Supported by WebView2 v1.0.3351.48. No credential data is read by app code.
            await core.Profile.ClearBrowsingDataAsync();
            _storage.Trace("WEB","BROWSING_DATA_CLEARED","DONE");
            BeginStartupRouting();
            core.Navigate(_temChanMode ? TemChanList : Target);
        }
        catch
        {
            _storage.Trace("WEB","BROWSING_DATA_CLEAR_FAILED","ERROR");
            BeginStartupRouting();
            throw;
        }
        finally { _clearingProfile=false; }
    }
    public void StopStartupRouting()=>_startupRouting=false;
    public void BeginStartupRouting()
    {
        _startupRouting=!_temChanMode;
        _startupRedirects=0;
    }
    public async Task<BrowserSetupPeek?> SetupPeekAsync()
    {
        if(!Ready||_view.CoreWebView2==null)return null;
        try
        {
            var raw=await _view.CoreWebView2.ExecuteScriptAsync(
                "window.__supraPackLeV1?.setupPeek() || {ok:false,reason:'NO_SCRIPT'}");
            var result=JsonSerializer.Deserialize<BrowserSetupPeek>(raw);
            if(result?.reason=="NO_SCRIPT")
            {
                // Angular routing may reach packing before a new document's
                // script has finished registering. Install once on the live
                // packing document rather than leaving the operator waiting.
                if(Uri.TryCreate(_view.CoreWebView2.Source,UriKind.Absolute,out var uri) &&
                   uri.Host.Equals("wms-supra.winmart.vn",StringComparison.OrdinalIgnoreCase) &&
                   uri.AbsolutePath.TrimEnd('/').Equals("/sft3/app/saleorder/packing",
                       StringComparison.OrdinalIgnoreCase))
                {
                    await _view.CoreWebView2.ExecuteScriptAsync(WmsWorkflowJs.Script);
                    _storage.Trace("SETUP","SCRIPT_REINJECTED","DONE");
                    raw=await _view.CoreWebView2.ExecuteScriptAsync(
                        "window.__supraPackLeV1?.setupPeek() || {ok:false,reason:'NO_SCRIPT'}");
                    result=JsonSerializer.Deserialize<BrowserSetupPeek>(raw);
                }
            }
            return result;
        }
        catch(Exception ex)
        {
            _storage.TraceException("SETUP","SETUP_PEEK_EXCEPTION",ex);
            _storage.Trace("SETUP","SETUP_PEEK_FAILED","ERROR");
            return null;
        }
    }
    public async Task<BrowserResult> SetupActionAsync(string action)
    {
        if(!Ready||_view.CoreWebView2==null)return new(){reason="WEB_NOT_READY"};
        try
        {
            var script="window.__supraPackLeV1?.setupPerform("+
                JsonSerializer.Serialize(action)+") || {ok:false,reason:'NO_SCRIPT'}";
            var raw=await _view.CoreWebView2.ExecuteScriptAsync(script);
            return JsonSerializer.Deserialize<BrowserResult>(raw)??new(){reason="INVALID_SCRIPT_RESULT"};
        }
        catch(Exception ex)
        {
            _storage.TraceException("SETUP","SETUP_ACTION_EXCEPTION",ex);
            return new(){reason="SCRIPT_CALL_FAILED"};
        }
    }
    public async Task<BrowserPeek?> PeekAsync()
    {
        if(!Ready||_view.CoreWebView2==null)return null;
        try
        {
            var raw=await _view.CoreWebView2.ExecuteScriptAsync(
                "window.__supraPackLeV1?.peek() || {ok:false,reason:'NO_SCRIPT'}");
            return JsonSerializer.Deserialize<BrowserPeek>(raw);
        }
        catch(Exception ex)
        {
            _storage.TraceException("LOOSE","PEEK_EXCEPTION",ex);
            return null;
        }
    }
    public async Task<BrowserResult> PerformAsync(string action,string? value=null)
    {
        if(!Ready||_view.CoreWebView2==null)return new(){reason="WEB_NOT_READY"};
        try
        {
            var script="window.__supraPackLeV1?.perform("+
                JsonSerializer.Serialize(action)+","+JsonSerializer.Serialize(value??"")+
                ") || {ok:false,reason:'NO_SCRIPT'}";
            var raw=await _view.CoreWebView2.ExecuteScriptAsync(script);
            return JsonSerializer.Deserialize<BrowserResult>(raw)??new(){reason="INVALID_SCRIPT_RESULT"};
        }
        catch(Exception ex)
        {
            _storage.TraceException("LOOSE","ACTION_EXCEPTION",ex);
            return new(){reason="SCRIPT_CALL_FAILED"};
        }
    }
    public async Task EnterAsync()
    {
        if(!Ready||_view.CoreWebView2==null)throw new InvalidOperationException("WMS chưa sẵn sàng.");
        // CDP Input only to model a real scanner's Enter key, never any CDP Network operations.
        var core=_view.CoreWebView2;
        await core.CallDevToolsProtocolMethodAsync("Input.dispatchKeyEvent",
            "{\"type\":\"rawKeyDown\",\"key\":\"Enter\",\"code\":\"Enter\",\"windowsVirtualKeyCode\":13}");
        await core.CallDevToolsProtocolMethodAsync("Input.dispatchKeyEvent",
            "{\"type\":\"char\",\"text\":\"\\r\",\"windowsVirtualKeyCode\":13}");
        await core.CallDevToolsProtocolMethodAsync("Input.dispatchKeyEvent",
            "{\"type\":\"keyUp\",\"key\":\"Enter\",\"code\":\"Enter\",\"windowsVirtualKeyCode\":13}");
    }
}
