
    (() => {
      'use strict';
      if (window.__supraTemChanV1) return;
      const compact = s => String(s ?? '').replace(/\s+/g,' ').trim();
      const norm = s => compact(s).normalize('NFC').toLocaleLowerCase('vi');
      const visible = el => !!el && el.isConnected &&
        el.getClientRects().length > 0 && getComputedStyle(el).visibility !== 'hidden' &&
        getComputedStyle(el).display !== 'none';
      const enabled = el => visible(el) && !el.disabled &&
        el.getAttribute('aria-disabled') !== 'true';
      const unique = els => els.length === 1 ? els[0] : null;
      const expectedStatus = 'đã lưu trữ hàng sau đóng gói';
      const gatherStatus = 'đã lấy hàng';
      const onlyDigits = value => /^[1-9]\d*$/.test(String(value || '').trim());
      const positiveInt = value => {
        const s = String(value ?? '').trim();
        const n = Number(s);
        return onlyDigits(s) && Number.isSafeInteger(n) ? n : null;
      };
      const pathOk = so => /^[A-Z0-9_-]{5,50}$/.test(so) &&
        location.protocol === 'https:' && location.hostname === 'wms-supra.winmart.vn' &&
        location.pathname.replace(/\/$/,'') === '/sft3/app/saleorder/details/' + so &&
        location.search === '?PickType=PickOrder';
      // Read a status only when it is paired with the exact "Trạng thái" label.
      // WMS layouts have nested wrappers and decorative text nodes; assuming the
      // *first* following text node is the value produced false STATUS_NOT_READY.
      // Never accept a status word elsewhere on the page or guess from its color.
      const statusEvidence = () => {
        if (!document.body) return {known:false,valid:false};
        // Field recording 2026-10-23 confirmed WMS's order header renders the
        // green status in a mat-grid-tile, while the "Trạng thái:" caption may
        // live in a DIFFERENT mat-grid-tile. Anchor the value to that header,
        // not to DOM siblings or pixel coordinates.
        const headerStatus=[...document.querySelectorAll('mat-grid-list mat-grid-tile')]
          .filter(tile=>visible(tile) && !tile.closest('mat-dialog-container,[role="dialog"]'))
          .filter(tile=>{
            const text=norm(tile.innerText || tile.textContent);
            return text===expectedStatus ||
              text==='trạng thái: '+expectedStatus ||
              text==='trạng thái '+expectedStatus;
          });
        const gatherTiles=[...document.querySelectorAll('mat-grid-list mat-grid-tile')]
          .filter(tile=>visible(tile)&&!tile.closest('mat-dialog-container,[role="dialog"]'))
          .filter(tile=>[gatherStatus,'trạng thái: '+gatherStatus,'trạng thái '+gatherStatus].includes(norm(tile.innerText||tile.textContent)));
        if(headerStatus.length===1 && gatherTiles.length===0) return {known:true,valid:true,source:'ORDER_HEADER_TILE'};
        if(gatherTiles.length===1 && headerStatus.length===0) return {known:true,valid:false,gatherEligible:true,source:'ORDER_HEADER_TILE'};
        if(gatherTiles.length>0 && headerStatus.length>0 || gatherTiles.length>1)return {known:false,valid:false,source:'HEADER_STATUS_AMBIGUOUS'};
        if(headerStatus.length>1) return {known:false,valid:false,source:'HEADER_STATUS_AMBIGUOUS'};
        const walker = document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);
        const labels = [], values = [];
        let node;
        while ((node = walker.nextNode())) {
          const el = node.parentElement;
          if (!el || !visible(el) || ['SCRIPT','STYLE'].includes(el.tagName)) continue;
          const val=norm(node.textContent);
          if (/^trạng thái\s*:?$/.test(val)) labels.push(node);
        }
        if (labels.length !== 1) return {known:false,valid:false};
        const label = labels[0];
        // Most WMS revisions render the label and its value inside a common row.
        // Limit to local ancestors; the whole summary containing other fields
        // must not be treated as status evidence.
        for (let el=label.parentElement,depth=0;el && depth<4;el=el.parentElement,depth++) {
          const raw=compact(el.innerText || el.textContent);
          if (raw.length>0 && raw.length<=200 &&
              /trạng thái\s*:/i.test(raw) && norm(raw)==='trạng thái: '+expectedStatus &&
              !/loại đơn hàng xuất\s*:/i.test(raw))
            return {known:true,valid:true};
        }
        // Last resort: search a small sequence of *visible leaf text nodes*
        // following that label, stopping at the next labeled field.
        const scan=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);
        let inField=false,steps=0;
        while ((node=scan.nextNode())) {
          if (node===label) {inField=true;continue;}
          if (!inField)continue;
          const el=node.parentElement;
          if (!el || !visible(el))continue;
          const value=norm(node.textContent);
          if (!value)continue;
          if (/^[^:]{2,65}:$/.test(value))break;
          if (value===expectedStatus)return {known:true,valid:true};
          if (value===gatherStatus)return {known:true,valid:false,gatherEligible:true};
          // A single explicit other status is evidence of not-ready; loose
          // captions or decoration are NOT business-status values.
          if (/^(?:đang|chưa|chờ|đã|hủy|huỷ|mới)(?:\s|$)/u.test(value) && value.length<=110)
            values.push(value);
          if (++steps>=9)break;
        }
        return values.length===1 ? {known:true,valid:false} :
          {known:false,valid:false};
      };
      // Match only the explicit order-type label and its own value. Unknown or
      // conflicting evidence never authorizes a gather, correction or print.
      const orderTypeEvidence = () => {
        const label='loại đơn hàng xuất';
        const tiles=[...document.querySelectorAll('mat-grid-list mat-grid-tile')]
          .filter(el=>visible(el)&&!el.closest('mat-dialog-container,[role="dialog"]'));
        const values=[];
        const accept=v=>{v=norm(v);if(v&&v.length<=65&&!v.includes(':'))values.push(v);};
        for(let i=0;i<tiles.length;i++){
          const t=norm(tiles[i].innerText||tiles[i].textContent);
          if(t===label||t===label+':'){
            if(i+1<tiles.length)accept(tiles[i+1].innerText||tiles[i+1].textContent);
          }else if(t.startsWith(label+':'))accept(t.slice(label.length+1));
        }
        const walker=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);
        let node,awaiting=false;
        while((node=walker.nextNode())){
          const el=node.parentElement;
          if(!el||!visible(el)||el.closest('mat-dialog-container,[role="dialog"],script,style'))continue;
          const t=norm(node.textContent);
          if(!t)continue;
          if(awaiting){accept(t);awaiting=false;}
          if(t===label||t===label+':')awaiting=true;
          else if(t.startsWith(label+':'))accept(t.slice(label.length+1));
        }
        const uniqueValues=[...new Set(values)];
        return {orderTypeKnown:uniqueValues.length===1,orderTypeEven:uniqueValues.length===1&&uniqueValues[0]==='chẵn'};
      };
      // The SO header contains the verified aggregate: e.g. "24 (unit) / 1 (sku)".
      // Never infer the SKU count from the package table or an unrelated label.
      const skuEvidence = () => {
        const raw = compact(document.body?.innerText || document.body?.textContent || '');
        const re = /Tổng số lượng\s*\/\s*Tổng SKU\s*:\s*(\d+)\s*\(\s*unit\s*\)\s*\/\s*(\d+)\s*\(\s*sku\s*\)/ig;
        const matches=[...raw.matchAll(re)];
        if(matches.length===1) {
          const units=Number(matches[0][1]), sku=Number(matches[0][2]);
          if(Number.isSafeInteger(sku)&&sku>0&&Number.isSafeInteger(units)&&units>0)
            return {skuKnown:true,skuCount:sku,unitCount:units};
        }
        // Angular can split the heading and count across separate grid tiles.
        const tiles=[...document.querySelectorAll('mat-grid-list mat-grid-tile')]
          .filter(el=>visible(el) && !el.closest('mat-dialog-container,[role="dialog"]'));
        const indices=tiles.map((tile,i)=>norm(tile.innerText||tile.textContent).includes('tổng số lượng / tổng sku')?i:-1)
          .filter(i=>i>=0);
        if(indices.length===1) {
          const near=compact(tiles.slice(indices[0],indices[0]+4)
            .map(el=>el.innerText||el.textContent).join(' '));
          const m=near.match(/(\d+)\s*\(\s*unit\s*\)\s*\/\s*(\d+)\s*\(\s*sku\s*\)/i);
          if(m) {
            const units=Number(m[1]),sku=Number(m[2]);
            if(Number.isSafeInteger(units)&&units>0&&Number.isSafeInteger(sku)&&sku>0)
              return {skuKnown:true,skuCount:sku,unitCount:units};
          }
        }
        return {skuKnown:false,skuCount:0,unitCount:0};
      };
      const tabs = () => [...document.querySelectorAll('[role="tab"],.mat-tab-label')]
        .filter(el => visible(el) && norm(el.innerText) === 'thông tin kiện hàng');
      const selectedTab = () => tabs().length === 1 &&
        (tabs()[0].getAttribute('aria-selected') === 'true' ||
        tabs()[0].classList.contains('mat-tab-label-active') ||
        tabs()[0].getAttribute('aria-current') === 'page');
      const printButtons = () => [...document.querySelectorAll('button.app-table-action-button')]
        .filter(el => enabled(el) &&
          // Recorded real WMS HTML uses <mat-row><mat-cell> (Angular Material),
          // not <tr>. Require an actual data row, never an unrelated page button.
          !!el.closest('mat-row,tr,[role="row"]') &&
          !!el.closest('mat-cell,td,[role="gridcell"]') &&
          norm(el.querySelector('mat-icon,.mat-icon')?.textContent || el.innerText) === 'print');
      const modal = () => {
        // Angular Material can expose both a role=dialog wrapper and a
        // mat-dialog-container child for the SAME dialog. Prefer the concrete
        // container rather than counting those nested nodes as two dialogs.
        const containers=[...document.querySelectorAll('mat-dialog-container')]
          .filter(el=>visible(el) && norm(el.innerText).includes('tùy chọn in nhãn'));
        if(containers.length)return unique(containers);
        const roles=[...document.querySelectorAll('[role="dialog"]')]
          .filter(el=>visible(el) && norm(el.innerText).includes('tùy chọn in nhãn'));
        return unique(roles);
      };
      const numericDisplay = value => {
        const raw=String(value??'').trim();
        return /^[0-9.,+\\-]{1,20}$/.test(raw) ? raw : 'KHÔNG ĐỌC ĐƯỢC';
      };
      const modalInfo = (so) => {
        const dlg = modal();
        if (!dlg) {
          const any=[...document.querySelectorAll('mat-dialog-container'),...document.querySelectorAll('[role="dialog"]')]
            .some(el=>visible(el)&&norm(el.innerText).includes('tùy chọn in nhãn'));
          return {dialogOpen:any,rangeValid:false,dialogReason:any?'PRINT_DIALOG_AMBIGUOUS':'PRINT_DIALOG_ABSENT'};
        }
        const inputs = [...dlg.querySelectorAll('input[name="startPackage"]')].filter(visible);
        const ends = [...dlg.querySelectorAll('input[name="endPackage"]')].filter(visible);
        if (inputs.length !== 1 || ends.length !== 1)
          return {dialogOpen:true, rangeValid:false, dialogReason:'PACKAGE_INPUT_AMBIGUOUS'};
        const m = compact(dlg.innerText).match(/Tổng số thùng:\s*([^ ]+)/i);
        const total = positiveInt(m && m[1]);
        const start = positiveInt(inputs[0].value);
        const end = positiveInt(ends[0].value);
        const text = compact(dlg.innerText);
        const soMatch = [...text.matchAll(/Mã SO:\s*([A-Z0-9_-]+)(?=\s|$)/gi)].length===1 && text.match(/Mã SO:\s*([A-Z0-9_-]+)(?=\s|$)/i)?.[1]===so;
        const valid = !!total && !!start && !!end && start <= end && end <= total && soMatch;
        return {
          dialogOpen:true, rangeValid:valid,
          dialogReason: !soMatch?'MODAL_SO_MISMATCH':!total?'TOTAL_NOT_INTEGER':
                  !start?'START_NOT_INTEGER':!end?'END_NOT_INTEGER':
                  start>end || end>total?'RANGE_OUT_OF_BOUNDS':'OK',
          // Only aggregate counts, never SO/customer or credentials.
          total:total||0, begin:start||0, finish:end||0,
          totalRaw:numericDisplay(m && m[1]),finishRaw:numericDisplay(ends[0].value),
          fullRange:!!valid && start===1 && end===total
        };
      };
      // Never click through another visible dialog, or continue past explicit WMS errors.
      // Closing the exact label dialog is only UI-level acknowledgement, not a printer receipt.
      const printAlerts=()=>{
        const printDialog=modal();
        const dialogs=[...document.querySelectorAll('mat-dialog-container'),...document.querySelectorAll('[role="dialog"]')].filter(visible);
        const blockingDialog=dialogs.some(el=>!printDialog||
          (el!==printDialog&&!el.contains?.(printDialog)&&!printDialog.contains?.(el)));
        const notices=[...document.querySelectorAll('mat-snack-bar-container,[role="alert"]'),...dialogs];
        const printFailure=notices.some(el=>{
          if(!visible(el)||el===printDialog)return false;
          const t=norm(el.innerText||el.textContent);
          return /(?:^|\s)(?:lỗi|thất bại|không thành công|không thể in|in không thành công|error|failed)(?:[\s:!.]|$)/u.test(t);
        });
        return {blockingDialog,printFailure};
      };
      const detail = so => {
        if (!pathOk(so)) return {ok:false,reason:'WRONG_PAGE'};
        const evidence = statusEvidence();
        const orderType=orderTypeEvidence();
        const known = evidence.known;
        const statusValid = evidence.valid;
        const hasTab = tabs().length === 1;
        const sku=skuEvidence();
        return {ok:true,...orderType,reason:!orderType.orderTypeKnown?'ORDER_TYPE_UNKNOWN':!orderType.orderTypeEven?'ORDER_TYPE_NOT_EVEN':!known?'STATUS_NOT_LOCATED':!statusValid?'STATUS_NOT_READY':
              !hasTab?'PACKAGE_TAB_AMBIGUOUS':'OK',
          statusKnown:known,statusValid,gatherEligible:evidence.gatherEligible===true,statusSource:evidence.source || (known?'LABEL':'UNKNOWN'),tabReady:hasTab,
          tabSelected:selectedTab(),printCount:printButtons().length,
          ...sku,
          ...modalInfo(so),...printAlerts()};
      };
      const exactBatch = (p,b) => b && [b.begin,b.finish,b.total].every(Number.isSafeInteger) &&
        b.begin>0 && b.finish>=b.begin && b.finish<=b.total &&
        (b.begin-1)%100===0 && b.finish===Math.min(b.total,b.begin+99) &&
        p.total===b.total && p.dialogOpen && p.rangeValid && p.tabSelected && p.skuKnown &&
        p.begin===b.begin && p.finish===b.finish;
      const action = (name,so,batch) => {
        const p = detail(so);
        if (p.blockingDialog || p.printFailure)return {ok:false,reason:'WMS_DIALOG_OR_ERROR'};
        if (!p.ok || !p.orderTypeEven || !p.statusValid || !p.tabReady)
          return {ok:false,reason:p.reason};
        if (name === 'TAB') {
          if (p.tabSelected) return {ok:true,reason:'ALREADY_ACTIVE'};
          const tab = unique(tabs());
          if (!enabled(tab)) return {ok:false,reason:'TAB_NOT_UNIQUE'};
          tab.click();
          return {ok:true,reason:'TAB_CLICKED'};
        }
        if (name === 'OPEN_PRINT') {
          if (!p.tabSelected || p.dialogOpen) return {ok:false,reason:'NOT_PACKAGE_TAB'};
          const button = unique(printButtons());
          if (!button) return {ok:false,reason:'PRINT_ROW_NOT_UNIQUE'};
          button.click();
          return {ok:true,reason:'PRINT_DIALOG_REQUESTED'};
        }
        if (name === 'SET_BATCH') {
          if (!p.dialogOpen || !p.rangeValid || !p.tabSelected || !p.skuKnown ||
              !batch || ![batch.begin,batch.finish,batch.total].every(Number.isSafeInteger) ||
              p.total!==batch.total || batch.begin<1 || (batch.begin-1)%100!==0 ||
              batch.finish!==Math.min(batch.total,batch.begin+99) || batch.begin>batch.finish)
            return {ok:false,reason:'INVALID_BATCH'};
          const dlg=modal();
          const start=unique([...dlg.querySelectorAll('input[name="startPackage"]')].filter(enabled));
          const end=unique([...dlg.querySelectorAll('input[name="endPackage"]')].filter(enabled));
          if(!start||!end)return {ok:false,reason:'PACKAGE_INPUT_AMBIGUOUS'};
          const setter=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value')?.set;
          if(!setter)return {ok:false,reason:'INPUT_SETTER_ABSENT'};
          // End first when extending; start first when shrinking below the current start.
          const fill=(el,value)=>{setter.call(el,String(value));el.dispatchEvent(new Event('input',{bubbles:true}));el.dispatchEvent(new Event('change',{bubbles:true}));};
          if(batch.finish<p.begin){fill(start,batch.begin);fill(end,batch.finish);}
          else{fill(end,batch.finish);fill(start,batch.begin);}
          return {ok:true,reason:'BATCH_FIELDS_SET'};
        }
        if (name === 'PRINT_LABEL') {
          if (!p.dialogOpen || !p.rangeValid || !p.tabSelected || !p.skuKnown ||
              (batch ? !exactBatch(p,batch) : (!p.fullRange || p.total>100)))
            return {ok:false,reason:p.dialogReason || 'INVALID_RANGE'};
          const dlg = modal();
          if (!dlg) return {ok:false,reason:'PRINT_DIALOG_ABSENT'};
          const buttons = [...dlg.querySelectorAll('button')]
            .filter(el=>enabled(el) && norm(el.innerText)==='in nhãn');
          const button=unique(buttons);
          if (!button) return {ok:false,reason:'PRINT_CONFIRM_AMBIGUOUS'};
          // Single, explicitly requested non-idempotent print command. Never retry.
          button.click();
          return {ok:true,reason:'PRINT_COMMAND_SENT'};
        }
        return {ok:false,reason:'UNKNOWN_ACTION'};
      };
      window.__supraTemChanV1 = {peek:detail,perform:action};
    })();
    