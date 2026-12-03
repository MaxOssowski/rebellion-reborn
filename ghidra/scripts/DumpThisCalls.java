// For every direct call, report whether the caller passes its own `this`
// (the ECX it was entered with) on to the callee in ECX: MSVC __thiscall.
//
// ECX is caller-saved, so before each call the compiler either leaves the
// entry ECX untouched (no call and no ECX write since the function entry, in
// straight-line code), or reloads ECX from a callee-saved register that the
// function only ever assigns from the entry ECX (`MOV ESI,ECX`). Anything
// else (a spilled slot, LEA of a member, a branch in between) is reported as
// unknown, never as `this`. `load:<off>` is ECX loaded from a field of
// `this` (`MOV ECX,[ESI+0x2c]`: the callee runs on the object's class record),
// `lea:<off>` its address.
//
// Output TSV: caller, callee, call address, kind (entry|saved|lea:<off>|load:<off>|other)
// Arguments: OUT.tsv
//@category OpenRebellion

import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.lang.Register;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.listing.InstructionIterator;
import ghidra.program.model.scalar.Scalar;
import ghidra.program.model.symbol.Reference;

import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Map;

public class DumpThisCalls extends GhidraScript {
    private static boolean writes(Instruction insn, String reg) {
        for (Object o : insn.getResultObjects()) {
            if (o instanceof Register && ((Register) o).getBaseRegister().getName().equals(reg)) {
                return true;
            }
        }
        return false;
    }

    private static boolean isEcx(Object o) {
        return o instanceof Register && ((Register) o).getName().equals("ECX");
    }

    /** True when ECX still holds the entry value just before `insn`. */
    private boolean entryEcxAt(Instruction insn, Function caller) {
        Instruction prev = insn;
        for (int steps = 0; steps < 40; steps++) {
            if (prev.getAddress().equals(caller.getEntryPoint())) {
                return true;
            }
            for (Reference ref : getReferencesTo(prev.getAddress())) {
                if (ref.getReferenceType().isFlow() && !ref.getReferenceType().isCall()) {
                    return false;
                }
            }
            prev = prev.getPrevious();
            if (prev == null || !caller.getBody().contains(prev.getAddress())
                || prev.getFlowType().isCall() || prev.getFlowType().isJump() || writes(prev, "ECX")) {
                return false;
            }
        }
        return false;
    }

    @Override
    public void run() throws Exception {
        int written = 0;
        try (PrintWriter out = new PrintWriter(getScriptArgs()[0], StandardCharsets.UTF_8)) {
            for (Function caller : currentProgram.getFunctionManager().getFunctions(true)) {
                if (monitor.isCancelled()) {
                    break;
                }
                // Callee-saved registers assigned only from the entry ECX.
                Map<String, Integer> writesTo = new HashMap<>();
                Map<String, Boolean> fromEntryEcx = new HashMap<>();
                boolean beforeFirstCall = true;
                InstructionIterator all = currentProgram.getListing().getInstructions(caller.getBody(), true);
                while (all.hasNext()) {
                    Instruction insn = all.next();
                    String mnem = insn.getMnemonicString();
                    for (String reg : new String[] {"ESI", "EDI", "EBX", "EBP"}) {
                        if (!writes(insn, reg) || mnem.equals("PUSH") || mnem.equals("POP")) {
                            continue;
                        }
                        writesTo.merge(reg, 1, Integer::sum);
                        boolean copy = mnem.equals("MOV") && insn.getNumOperands() == 2
                            && insn.getOpObjects(1).length == 1 && isEcx(insn.getOpObjects(1)[0]);
                        fromEntryEcx.put(reg, copy && beforeFirstCall);
                    }
                    if (insn.getFlowType().isCall()) {
                        beforeFirstCall = false;
                    }
                }
                InstructionIterator it = currentProgram.getListing().getInstructions(caller.getBody(), true);
                while (it.hasNext()) {
                    Instruction call = it.next();
                    if (!call.getFlowType().isCall()) {
                        continue;
                    }
                    Function callee = null;
                    for (Reference ref : call.getReferencesFrom()) {
                        if (ref.getReferenceType().isCall()) {
                            callee = getFunctionAt(ref.getToAddress());
                        }
                    }
                    if (callee == null) {
                        continue;
                    }
                    String kind = "other";
                    Instruction prev = call.getPrevious();
                    int steps = 0;
                    while (prev != null && steps < 40 && caller.getBody().contains(prev.getAddress())) {
                        // Stop at a branch target that is not plain fall-through.
                        boolean joined = false;
                        for (Reference ref : getReferencesTo(prev.getNext() == null ? prev.getAddress() : prev.getNext().getAddress())) {
                            if (ref.getReferenceType().isFlow() && !ref.getReferenceType().isCall()) {
                                joined = true;
                            }
                        }
                        if (joined) {
                            break;
                        }
                        if (prev.getFlowType().isCall() || prev.getFlowType().isJump()) {
                            break;
                        }
                        if (writes(prev, "ECX")) {
                            String mnem = prev.getMnemonicString();
                            Object[] src = prev.getNumOperands() == 2 ? prev.getOpObjects(1) : new Object[0];
                            if (mnem.equals("MOV") && src.length == 1 && src[0] instanceof Register) {
                                String reg = ((Register) src[0]).getName();
                                if (writesTo.getOrDefault(reg, 0) == 1 && fromEntryEcx.getOrDefault(reg, false)) {
                                    kind = "saved";
                                }
                            } else if (mnem.equals("MOV") && src.length == 2 && src[0] instanceof Register
                                && src[1] instanceof Scalar && prev.getDefaultOperandRepresentation(1).startsWith("dword ptr [")) {
                                String reg = ((Register) src[0]).getName();
                                if (reg.equals("ECX") && entryEcxAt(prev, caller) || writesTo.getOrDefault(reg, 0) == 1 && fromEntryEcx.getOrDefault(reg, false)) {
                                    kind = "load:" + Long.toHexString(((Scalar) src[1]).getUnsignedValue());
                                }
                            } else if (mnem.equals("LEA") && src.length == 2 && src[0] instanceof Register
                                && src[1] instanceof Scalar) {
                                String reg = ((Register) src[0]).getName();
                                if (writesTo.getOrDefault(reg, 0) == 1 && fromEntryEcx.getOrDefault(reg, false)) {
                                    kind = "lea:" + Long.toHexString(((Scalar) src[1]).getUnsignedValue());
                                }
                            }
                            steps = -1;
                            break;
                        }
                        Address a = prev.getAddress();
                        prev = prev.getPrevious();
                        steps++;
                        if (a.equals(caller.getEntryPoint())) {
                            kind = "entry";
                            steps = -1;
                            break;
                        }
                    }
                    if (steps != -1 && prev != null && prev.getAddress().equals(caller.getEntryPoint())) {
                        kind = "entry";
                    }
                    out.println(caller.getEntryPoint() + "\t" + callee.getEntryPoint() + "\t" + call.getAddress() + "\t" + kind);
                    written++;
                }
            }
        }
        println("calls: " + written);
    }
}
